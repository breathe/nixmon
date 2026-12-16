//! One daemon at a time, which the daemon itself holds to: it takes a lock on a file beside
//! its socket and keeps it for as long as it lives. A second one finds the lock taken and
//! says so. The system lets go of the lock when the process that holds it is gone, however
//! it went, so none is left by a daemon that died.

use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::Path;

/// The lock, held until this is dropped.
pub struct Only {
    _held: File,
}

/// Take the lock at `lock`, or say that another daemon holds it.
pub fn only(lock: &Path) -> Result<Only, String> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .map_err(|error| format!("{}: {error}", lock.display()))?;
    // SAFETY: the descriptor is this file's, open for as long as `file` lives.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let error = std::io::Error::last_os_error();
        return Err(match error.kind() {
            std::io::ErrorKind::WouldBlock => {
                format!("another nixmon runs: it holds {}", lock.display())
            }
            _ => format!("{}: {error}", lock.display()),
        });
    }
    Ok(Only { _held: file })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_is_refused_while_the_first_lives_and_not_after() {
        let folder = std::env::temp_dir().join(format!("nixmon-only-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let lock = folder.join("lock");
        let first = only(&lock).unwrap();
        let refused = only(&lock).err().unwrap();
        assert!(refused.contains("another nixmon runs"), "{refused}");
        drop(first);
        only(&lock).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
