//! `nixmond`: the daemon. One runs at a time; it answers askers on its socket until it is
//! stopped.

use nixmon::kernel::Kernel;
use nixmon::serve::{BACKSTOP, Options, run};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const USAGE: &str = "usage: nixmond [--socket PATH] [--buffer BYTES] [--backstop SECONDS]";

/// Set when the daemon is asked to stop.
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_signal: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

struct Asked {
    socket: PathBuf,
    buffer_bytes: u32,
    backstop: Duration,
}

fn asked() -> Result<Asked, String> {
    let mut asked = Asked {
        socket: PathBuf::from(nixmon::SOCKET),
        buffer_bytes: 64 << 20,
        backstop: BACKSTOP,
    };
    let mut words = std::env::args_os().skip(1);
    while let Some(word) = words.next() {
        let name = word.to_string_lossy().into_owned();
        let mut value = || {
            words
                .next()
                .ok_or_else(|| format!("{name} needs a value\n{USAGE}"))
        };
        match name.as_str() {
            "--socket" => asked.socket = PathBuf::from(value()?),
            "--buffer" => {
                let said = value()?;
                asked.buffer_bytes = said
                    .to_str()
                    .and_then(|said| said.parse::<u32>().ok())
                    .filter(|bytes| bytes.is_power_of_two() && *bytes >= 4096)
                    .ok_or_else(|| {
                        format!("--buffer needs a number of bytes that is a power of two, 4096 or more, and was given {}", said.display())
                    })?;
            }
            "--backstop" => {
                let said = value()?;
                asked.backstop = said
                    .to_str()
                    .and_then(|said| said.parse::<u64>().ok())
                    .filter(|seconds| *seconds > 0)
                    .map(Duration::from_secs)
                    .ok_or_else(|| {
                        format!(
                            "--backstop needs a number of seconds, and was given {}",
                            said.display()
                        )
                    })?;
            }
            _ => return Err(format!("{name} is not understood\n{USAGE}")),
        }
    }
    Ok(asked)
}

fn serve() -> Result<(), String> {
    let asked = asked()?;
    let mut lock = asked.socket.clone().into_os_string();
    lock.push(".lock");
    let _only = nixmon::instance::only(&PathBuf::from(lock))?;
    for signal in [libc::SIGTERM, libc::SIGINT] {
        // SAFETY: `stop` only stores to an atomic, which a signal handler may do.
        unsafe { libc::signal(signal, stop as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
    let kernel = Kernel::load(asked.buffer_bytes);
    match &kernel {
        Ok(_) => eprintln!(
            "nixmond: the kernel took the programs; listening on {}",
            asked.socket.display()
        ),
        // It still answers: an asker is told why it is not watched for.
        Err(why) => eprintln!("nixmond: it cannot watch: {why}"),
    }
    run(
        &Options {
            socket: asked.socket,
            backstop: asked.backstop,
        },
        kernel,
        &STOP,
    )
}

fn main() -> ExitCode {
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("nixmond: {why}");
            ExitCode::FAILURE
        }
    }
}
