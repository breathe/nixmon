# nixmon

A tracing daemon for Linux. It follows one process tree in the kernel and says which
programs the tree's processes started and which files they opened, one event to a line.
Asked to (`nixmon-observe --usage`), it also says how long the tree ran on the machine's
processors and how much of the energy they drew is reckoned to be the tree's.

Its first use is as the observer of a run of provable: `provable prove
--observer nixmon-observe` has each step's record say what the step's processes opened
outside the step's own folders. provable is a project of its own
(<https://github.com/breathe/provable>): nixmon is neither part of it nor needs it to run.

It is built and tested for `x86_64-linux` only today.

Three rules hold everywhere in it:

- **It observes and never controls.** It starts no process and changes nothing it watches.
- **One daemon runs at a time**, which the daemon itself holds to.
- **It says what it could not see.** Records the kernel dropped are a `lost` line. A path
  it could not make whole is written with `"resolved":false`. Neither is passed off as
  nothing having happened.

## What is here

| Program | What it does | Privilege |
|---|---|---|
| `nixmond` | The daemon. Loads the tracing programs, listens on a socket, watches one tree at a time for whoever asks. | `CAP_BPF` and `CAP_PERFMON`, not root |
| `nixmon-observe` | What a run starts as its observer. Asks the daemon, and writes what it answers to the run's file. | none |

The programs that run in the kernel are in `bpf/nixmon.bpf.c` (C, compiled for the
kernel's virtual machine; the kernel checks them before it takes them). Everything else is
Rust.

What the tree uses is said in lines of its own; `docs/observer.md` says what is measured
(time) and what is reckoned from it (the tree's part of the energy), and what neither
knows. The reading of a real energy counter was tried by hand and is held by no test.

What nixmon is meant to be is in `docs/design.md`: the program that shows a person what
provable recorded on a machine. What stands between that and what is here is in
`docs/status.md`.

Not built yet: following a program the system starts for a step (`adopted`), energy
outside the processor, any interface for a person.

## Using it

The window, which is new and shows little yet (`docs/status.md`):

```
nix run .#window -- <repository>/.provable
```

The daemon:

On NixOS, take the flake's module and turn the service on:

```nix
{
  imports = [ nixmon.nixosModules.default ];
  services.nixmon.enable = true;
  # Whoever runs provable is of the group that may ask.
  users.users.someone.extraGroups = [ "nixmon" ];
}
```

Then:

```
provable prove --observer /run/current-system/sw/bin/nixmon-observe
```

`docs/observer.md` says what is written, what the service needs and why, and what is not
seen.

## Working on it

`nix develop` gives the toolchain. `provable prove` runs the checks:

| Check | What it is |
|---|---|
| `fmt`, `clippy`, `compile`, `tests` | The Rust code, with the kernel stood in for: no privilege needed. |
| `observed-latest`, `observed-default` | A machine booted by Nix with the daemon under its own unit, in which a real `provable prove --observer` runs and what it recorded is read. One for the newest kernel, one for the kernel a machine has when it asks for none. Root exists only inside that machine. |

Nothing here needs root on the machine it is developed on.

## Licence

MIT: see `LICENSE`. The programs that run in the kernel are under GPL-2.0-only or MIT, as
the kernel asks of what it loads.
