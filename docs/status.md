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

- **One at a time** is held by the daemon for itself. Nothing holds it for a window.

## The runs

- **The window does not exist.** Its frame, the lists of repositories, runs and steps,
  how a run stands, durations and the log: **after** provable's reader
  (`provable_steps::runs`) is on provable's main.
- **A step's use** (time on the processors, energy, files outside, what was lost):
  **after** the reader gives those values types.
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
