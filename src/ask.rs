//! `nixmon-observe`: the program a run starts as its observer. It has no privilege. It asks
//! the daemon to watch, and writes what the daemon answers to the run's file as it comes.
//!
//! A run starts it as `nixmon-observe --root PID --out FILE --under DIR …`, with a pipe on
//! its standard input, which is its lease:
//! - a line on the pipe renews the lease, and is passed on to the daemon;
//! - the pipe's end closes it: the daemon is told, writes its last line, and this ends.
//!
//! It always leaves the file saying what happened. Where the daemon cannot be reached, the
//! file's one line says so (`"ready":false`). Where the daemon is gone before it said its
//! last, this writes a last line in its place, with `"ended":"died"`.

use crate::{line, now_ms};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub struct Asked {
    /// The process whose descendants are followed.
    pub root: u32,
    /// The file the lines are written to.
    pub out: PathBuf,
    /// The run's own folders.
    pub under: Vec<PathBuf>,
    /// Where the daemon listens.
    pub socket: PathBuf,
    /// Whether to have what the tree uses said too (`usage` lines).
    pub usage: bool,
}

pub const USAGE: &str =
    "usage: nixmon-observe --root PID --out FILE [--under DIR ...] [--usage] [--socket PATH]";

/// What the words after the program's name ask for.
pub fn asked(words: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Asked, String> {
    let mut root = None;
    let mut out = None;
    let mut under = vec![];
    let mut socket = PathBuf::from(crate::SOCKET);
    let mut usage = false;
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let name = word.to_string_lossy().into_owned();
        let mut value = || {
            words
                .next()
                .ok_or_else(|| format!("{name} needs a value\n{USAGE}"))
        };
        match name.as_str() {
            "--root" => {
                let said = value()?;
                root = Some(
                    said.to_str()
                        .and_then(|said| said.parse::<u32>().ok())
                        .filter(|process| *process > 0)
                        .ok_or_else(|| {
                            format!(
                                "--root needs a process's number, and was given {}",
                                said.display()
                            )
                        })?,
                );
            }
            "--out" => out = Some(PathBuf::from(value()?)),
            "--under" => under.push(PathBuf::from(value()?)),
            "--socket" => socket = PathBuf::from(value()?),
            "--usage" => usage = true,
            _ => return Err(format!("{name} is not understood\n{USAGE}")),
        }
    }
    Ok(Asked {
        root: root.ok_or_else(|| format!("--root is needed\n{USAGE}"))?,
        out: out.ok_or_else(|| format!("--out is needed\n{USAGE}"))?,
        under,
        socket,
        usage,
    })
}

/// The words sent to the daemon: `observe` (`observe+usage` to have what the tree uses said
/// too), the process, each folder, each with an empty byte after it, and one more at the
/// end.
fn request(asked: &Asked) -> Vec<u8> {
    let mut said = if asked.usage {
        b"observe+usage\0".to_vec()
    } else {
        b"observe\0".to_vec()
    };
    said.extend(asked.root.to_string().into_bytes());
    said.push(0);
    for folder in &asked.under {
        said.extend(folder.as_os_str().as_bytes());
        said.push(0);
    }
    said.push(0);
    said
}

/// What has been written to the file, as far as this needs to know: how its first line
/// starts, and its last whole line.
#[derive(Default)]
struct Written {
    first: Option<Vec<u8>>,
    last: Vec<u8>,
    partial: Vec<u8>,
    /// Whether the bytes so far end in the middle of a line.
    mid_line: bool,
}

/// As much of the start of a line as is kept.
const KEPT: usize = 512;

impl Written {
    fn take(&mut self, bytes: &[u8]) {
        for piece in bytes.split_inclusive(|byte| *byte == b'\n') {
            let room = KEPT.saturating_sub(self.partial.len());
            self.partial.extend(&piece[..piece.len().min(room)]);
            self.mid_line = !piece.ends_with(b"\n");
            if !self.mid_line {
                let line = std::mem::take(&mut self.partial);
                if self.first.is_none() {
                    self.first = Some(line.clone());
                }
                self.last = line;
            }
        }
    }

    fn holds(line: &[u8], words: &[u8]) -> bool {
        line.windows(words.len()).any(|part| part == words)
    }

    /// Whether the daemon said it watches.
    fn watched(&self) -> bool {
        self.first
            .as_ref()
            .is_some_and(|first| Self::holds(first, b"\"ready\":true"))
    }

    /// Whether the daemon said anything of whether it watches.
    fn answered(&self) -> bool {
        self.first.is_some()
    }

    /// Whether the daemon said its last line.
    fn said_its_last(&self) -> bool {
        self.last.starts_with(b"{\"kind\":\"observed\"")
    }
}

/// Ask the daemon, and write what it answers to the file until it has said its last.
/// `lease` is the pipe the run holds. The error is one that left the file unwritten.
pub fn run(asked: &Asked, lease: impl Read + Send + 'static) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&asked.out)
        .map_err(|error| format!("{}: {error}", asked.out.display()))?;
    let mut write = |bytes: &[u8]| {
        file.write_all(bytes)
            .map_err(|error| format!("{}: {error}", asked.out.display()))
    };
    let not_ready = |why: String| {
        let mut out = vec![];
        line::not_ready(&mut out, &why);
        out
    };
    let mut daemon = match UnixStream::connect(&asked.socket) {
        Ok(daemon) => daemon,
        Err(error) => {
            return write(&not_ready(format!(
                "the nixmon daemon could not be reached at {}: {error}",
                asked.socket.display()
            )));
        }
    };
    if let Err(error) = daemon.write_all(&request(asked)) {
        return write(&not_ready(format!(
            "the nixmon daemon did not take the request: {error}"
        )));
    }
    // The lease: each line renews it, and its end closes it.
    let mut to_daemon = daemon
        .try_clone()
        .map_err(|error| format!("{}: {error}", asked.socket.display()))?;
    std::thread::spawn(move || {
        let mut lease = lease;
        let mut said = [0u8; 256];
        loop {
            match lease.read(&mut said) {
                Ok(0) => break,
                Ok(count) => {
                    let renewals = said[..count].iter().filter(|byte| **byte == b'\n').count();
                    if renewals > 0 && to_daemon.write_all(&vec![b'r'; renewals]).is_err() {
                        break;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = to_daemon.shutdown(std::net::Shutdown::Write);
    });
    let mut written = Written::default();
    let mut some = vec![0u8; 1 << 16];
    loop {
        match daemon.read(&mut some) {
            Ok(0) => break,
            Ok(count) => {
                write(&some[..count])?;
                written.take(&some[..count]);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    // The daemon is gone. What it left unsaid is said for it.
    let mut out = vec![];
    if written.mid_line {
        out.push(b'\n');
    }
    if !written.answered() {
        line::not_ready(&mut out, "the nixmon daemon closed before it answered");
    } else if written.watched() && !written.said_its_last() {
        line::cut_off(&mut out, now_ms(), "died");
    }
    if out.is_empty() { Ok(()) } else { write(&out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(said: &[&str]) -> Vec<std::ffi::OsString> {
        said.iter().map(std::ffi::OsString::from).collect()
    }

    #[test]
    fn the_words_a_run_starts_it_with_are_read() {
        assert_eq!(
            asked(words(&[
                "--root",
                "41",
                "--out",
                "/state/observed.jsonl",
                "--under",
                "/a",
                "--under",
                "/b"
            ])),
            Ok(Asked {
                root: 41,
                out: "/state/observed.jsonl".into(),
                under: vec!["/a".into(), "/b".into()],
                socket: crate::SOCKET.into(),
                usage: false,
            })
        );
        assert_eq!(
            asked(words(&["--socket", "/tmp/s", "--out", "o", "--root", "7"]))
                .unwrap()
                .socket,
            PathBuf::from("/tmp/s")
        );
        for (said, why) in [
            (vec!["--out", "o"], "--root is needed"),
            (vec!["--root", "7"], "--out is needed"),
            (
                vec!["--root", "seven", "--out", "o"],
                "--root needs a process's number",
            ),
            (
                vec!["--root", "0", "--out", "o"],
                "--root needs a process's number",
            ),
            (vec!["--root"], "--root needs a value"),
            (
                vec!["--root", "7", "--out", "o", "--loud"],
                "--loud is not understood",
            ),
        ] {
            let refused = asked(words(&said)).unwrap_err();
            assert!(refused.starts_with(why), "{said:?}: {refused}");
        }
    }

    #[test]
    fn the_request_names_the_process_and_each_folder() {
        let asked = Asked {
            root: 41,
            out: "o".into(),
            under: vec!["/scratch".into(), "/cache dir".into()],
            socket: "s".into(),
            usage: false,
        };
        assert_eq!(request(&asked), b"observe\x0041\0/scratch\0/cache dir\0\0");
        let with_usage = Asked { usage: true, ..asked };
        assert_eq!(
            request(&with_usage),
            b"observe+usage\x0041\0/scratch\0/cache dir\0\0"
        );
        assert!(
            super::asked(words(&["--root", "7", "--out", "o", "--usage"]))
                .unwrap()
                .usage
        );
    }

    #[test]
    fn what_was_written_is_known_however_it_arrived() {
        let said = b"{\"kind\":\"observer\",\"ready\":true}\n{\"kind\":\"fork\",\"pid\":1}\n{\"kind\":\"observed\",\"ended\":\"lease\"}\n";
        // In one piece, and a byte at a time.
        for size in [said.len(), 1, 7] {
            let mut written = Written::default();
            for piece in said.chunks(size) {
                written.take(piece);
            }
            assert!(
                written.answered() && written.watched() && written.said_its_last(),
                "{size}"
            );
            assert!(!written.mid_line);
        }
        let mut cut = Written::default();
        cut.take(&said[..said.len() - 20]);
        assert!(cut.watched() && !cut.said_its_last() && cut.mid_line);
        let mut refused = Written::default();
        refused.take(b"{\"kind\":\"observer\",\"ready\":false,\"why\":\"no\"}\n");
        assert!(refused.answered() && !refused.watched());
        assert!(!Written::default().answered());
    }
}
