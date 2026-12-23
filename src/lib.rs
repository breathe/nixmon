//! nixmon: a tracing daemon for Linux. It follows one process tree in the kernel and says
//! which programs the tree's processes started and which files they opened, one event to a
//! line.
//!
//! It observes and never controls: it starts no process and changes nothing it watches.
//! One daemon runs at a time (`instance`). What it could not see it says: records the
//! kernel dropped are a `lost` line, and a path it could not make whole is written with
//! `"resolved":false`.
//!
//! - `record`: a record as the programs in the kernel send it.
//! - `path`: a path from what a record holds.
//! - `line`: the lines written, one JSON object each.
//! - `watch`: one watched run, from records to lines.
//! - `kernel`: the programs, loaded and attached.
//! - `usage`: what the tree uses, from counts of time and energy to lines.
//! - `energy`: the energy counters the processor has.
//! - `serve`: the daemon, which answers one asker at a time on a socket.
//! - `ask`: the program a run starts as its observer, which asks the daemon and writes what
//!   it answers to the run's file.
//!
//! And what nixmon is to become (docs/design.md), which shows and gathers nothing:
//! - `runs`: what the window of runs shows, read through provable's reader.

pub mod ask;
pub mod energy;
pub mod instance;
pub mod kernel;
pub mod line;
pub mod path;
pub mod record;
pub mod runs;
pub mod serve;
pub mod usage;
pub mod watch;

/// The name the observer gives for itself, and its version.
pub const NAME: &str = "nixmon";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where the daemon listens unless told otherwise.
pub const SOCKET: &str = "/run/nixmon/observe.sock";

/// Milliseconds since 1970, now.
pub fn now_ms() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(now.as_millis()).unwrap_or(i64::MAX)
}
