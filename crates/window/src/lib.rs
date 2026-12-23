//! nixmon's window: what provable recorded on a machine, shown to a person
//! (docs/design.md). It shows and never controls, and gathers nothing.
//!
//! - `runs`: what the window of runs shows, read through provable's reader.
//! - `window`: the window that draws it.

pub mod runs;
pub mod window;
