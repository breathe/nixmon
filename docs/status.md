# What stands between nixmon and its design

Each entry is a gap between the code and `docs/design.md`, under the section of the
design it belongs to. Nothing of the design is built yet: what the repository holds today
is the tracing daemon the design replaces.

## The parts

- **The tracing is still here**: `bpf/`, `nixmond`, `nixmon-observe`, the NixOS module
  with its user and group, the machine tests (`nix/`), and the documents that describe
  them (`docs/observer.md`, most of the README). All of it goes. **After** every
  configuration that lists the module has stopped listing it: removed the other way
  round, such a configuration no longer evaluates.
- **The daemon can lose an event without saying so** (`docs/observer.md`, What is not
  seen: a program the kernel passed over). It is not repaired, because the daemon goes.

## The rules

- **One at a time** is held by the daemon for itself. Nothing holds it for the window: a
  second `nixmon` opens a second one.

## The runs

- **The window has been on no screen.** `nixmon STATE` (`crates/window`) shows one state
  folder's runs, a run's steps and what a step printed, and is tested with no screen. It
  was drawn into a picture of this repository's own runs and looked at. Nobody has opened
  it on a screen, and no machine installs it.
- **It follows nothing.** It reads when it opens, when something is picked and when
  "read again" is pressed. The design has it watch the status file and the folder of
  the run it shows.
- **What a step printed cannot be selected**, and is drawn whole: a long log is read in
  parts of 64 KiB and every part read is laid out.
- **The list of runs draws every row it has read**, fifty at a time, and not only those
  in view.
- **The repositories cannot be listed.** The status file has no reader nixmon may be
  built with: its type is inside provable's command, and is written, never read back.
  **After** provable gives one. Until then a state folder is named to nixmon by whoever
  starts it.
- **Why a step ran again** is in a step's record with no type (`reuse`). **After** the
  reader gives it one, as for a step's use.
- **A raw file that was not kept** is not said: the reader does not tell one that was let
  go for its size from one never written. **After** it does.
- **A step's use has been shown of no real step.** What a step used and what was seen of
  it are read and shown, and tested with records made for the tests. No repository on the
  machine this was written on had a step an observer watched in its last two days of
  runs, so the window has not drawn one.
- **A take of provable moves one of three pins.** The reader is named in the flake's lock,
  by its commit in `crates/window/Cargo.toml`, and by the hash of its source in
  `flake.nix`. The take that the gate makes by itself moves the first. Until it moves all
  three, the other two are moved by hand, and records of a form the reader does not know
  are shown as that.
- **"Ended" is worked out, not recorded**: a run killed between two of its steps reads as
  ended. **After** provable has a run record its end.

## The machine

- **Not built.** **After** the window of runs.
- **The machine's power** has no source nixmon may read. **When** provable's collector
  offers it to one who only reads.

## What processes do, as it happens

- **Not built.** **After** provable's collector answers more than one asker at a time,
  and **when** the runs and the machine show the view is wanted.

## What a step says of itself

- **Not built, and nothing gathers it.** **After** provable gathers it; whether it is
  worth gathering is a question in provable's own status. The first window leaves no
  room for it.

## The window

- **The Iced code this is to follow has not been read** by whoever writes nixmon's: the
  checkout of it on the machine nixmon is written on was out of date.
- **That code has no licence file**, only a licence named in its manifest, so there is no
  notice to carry with a copy. **After** it has one.

## Questions

None is open.
