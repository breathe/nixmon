# Where nixmon is going

This is a design, not a description: nothing in it is built. What nixmon is today is in
the README and `docs/observer.md`.

## The change

nixmon began as the program that watches a process tree in the kernel for provable.
provable now has a collector of its own for Linux, which does that and counts a step's
time and energy as well. It was made from nixmon's code: of the 42 tests here, 41 are
there under the same names, and every case of the machine test here has one there. Two
daemons doing one job is one too many, and the one inside provable is the one provable
is tested against.

So the parts change hands:

- **provable gathers, records and judges.** The collector that holds a privilege, the
  lines it writes and the records of a run are provable's.
- **nixmon shows.** It becomes the program a person opens on a Linux machine to see what
  provable recorded there, and later what the machine itself is doing.

## The rules, restated for a program that shows

The three rules stay. Two of them need other words once there is a window.

- **It shows and never controls.** It changes nothing it shows: it starts no run, stops
  none, admits nothing, deletes no record. It holds no privilege and asks for none; what
  it cannot read as the person who opened it, it does not show. Whether it may start
  another program to read with (provable's own command) is an open question below: the
  rule as first written says it starts no process.
- **One at a time.** A second nixmon for the same person does not open a second window;
  the program itself holds to that.
- **It says what it could not see.** A reading that was lost, late, cut short or never
  taken is drawn as that. It is never drawn as nothing, and never as zero. This is the
  rule most easily broken by a picture, and each kind of gap is named under each step.

## The steps

Each is useful without the ones after it.

### 1. The runs

A window of the runs of the repositories on this machine.

What it shows:

- **The repositories** that have run here, and for each how its checks last ended.
- **The runs**: those going on and the recent ones, newest first. For each: the command
  that began it, when, how long, how it ended.
- **A run's steps**, in order: the check, how it ended and why, why it ran again where a
  pass was there, when it began and how long it took.
- **A step's use**: its time on the processors, its energy with how that was reckoned and
  the whole it is a part of, the files it reached outside its key, and what the collector
  lost while it ran.
- **A step's log**, as text that can be selected.

The gaps it must be able to draw, each told apart from the others:

| Gap | What is shown |
|---|---|
| The run was not watched (no collector, or it was stopped) | "not watched", with why if the record says |
| The step was watched and records were lost | the count lost, beside every figure it bears on |
| Energy is not counted on this machine | "not counted"; no figure |
| A list in the record was cut short (paths past the most a record keeps) | how many more there were |
| The run's raw file was not kept (it was large) | "not kept" |
| A run began and never said it ended, and its process is gone | "ended without saying" |
| A record of a schema this nixmon does not know | "a record nixmon cannot read", with the schema's name |
| The run's records were removed since | "removed" |

Left out of this step, on purpose:

- Anything that acts: running a check again, admitting, stopping a run.
- Other machines. Only what is recorded on this one.
- Deployments, takes, targets and channels. The status of the machine holds them; a
  window of them is its own step if it is wanted.
- Figures over many runs (how a check's time has moved). The records allow it; it wants
  its own design.
- Search.

### 2. The tracing is retired

`bpf/`, `nixmond`, `nixmon-observe`, the NixOS module with its user and group, and the
machine tests go, once nothing uses them. The order matters:

1. Whatever configuration takes the module stops taking it, and the service is stopped.
2. Then the module and the programs are removed here.

Removed the other way round, a configuration that names the module no longer evaluates.

One thing is known of the daemon while it still runs, and is written in
`docs/observer.md`: the kernel can pass over one of its programs and count that where
`nixmond` does not look. It is not being repaired, because the daemon is going.

### 3. The machine

Processors by core, memory, disks, the network, graphics, temperatures: read from
`/proc`, `/sys` and `hwmon`, without privilege, and only while the window that shows
them is visible.

What a person may not read is said, not guessed. On the machine this was written on, the
processor's energy counters are root's alone (`powercap`) or need a capability (the
kernel's events), so a nixmon without privilege has no figure for the machine's power.
It shows "not readable" there until provable's collector offers the figure to one who
only reads.

### 4. What processes do, as it happens

The live view of a tree, from provable's collector. The collector answers one asker at a
time, and a window that held it would turn a run away. That is provable's to change, and
only if steps 1 and 3 show the view is wanted.

### 5. What a step says of itself

Everything above is seen from outside a process: what it opened, how long it ran, what
it drew. None of it knows what the program was doing. A program can say that itself, and
many already do: in Rust the libraries of the common kind speak through one interface
(`tracing`: a stretch of work with its beginning, its end and what it is part of, and
things that happened, each with named values), and the older ones through another
(`log`). Nothing in the language's own library defines either; they are what the crates
agreed on.

What only the program can say:

- **Why time passed.** Which request, query, file or test a stretch of time was for, and
  which stretch it was part of. From outside there is only a process that ran.
- **Its own counts.** Requests served, cache hits, rows read, the length of a queue.
- **What it decided.** A retry, a fallback, an error it handled and went on from.
- **What ties work together across processes.** That this stretch in one process was
  caused by that one in another, where the two are not parent and child.

The parts fall as the rest do:

- **provable gathers it.** A step's processes are given somewhere to say it, and what
  they say is kept with the step. provable has a place where a step sends events of its
  own already; whether that carries this at the rate programs speak is not known. Two
  other ways in exist and are provable's to weigh: the wire form other languages share
  (OTLP), taken on a socket of the machine's own, and the marks a program leaves for the
  kernel to stop at (USDT), which the collector could read where it already is and which
  cost a program nearly nothing while nobody reads them.
- **nixmon shows it**, beside the step's time and energy: where the step's time went by
  the program's own account, laid against what the kernel saw.

The third rule bears on it twice. What a program says is its own word and is drawn as
that, apart from what was measured. And what was said and not kept (dropped because the
way in was full, or cut because it was too much) is counted and shown.

It waits on provable gathering it, and is after the runs and the machine.

## How it reads

nixmon reads through what provable supports and parses none of provable's files by
itself. A file's layout is provable's to change; a reader that guessed it would one day
show a wrong figure with nothing to say so.

- **What there is, and that something changed:** the status file provable keeps for the
  machine (`status.json` in its cache folder), which lists every repository that has run
  and is replaced whole at each change. nixmon watches that one file. It polls nothing.
- **A run's steps and a step's use:** not in the status file. This needs one supported
  reader from provable, and step 1 waits on it. What the window asks of it:
  1. the runs of a repository, newest first, a page at a time, each with its command,
     its times and how it ended, and whether it is going on, ended, or ended without
     saying;
  2. the steps of a run, each with what the list above shows;
  3. one step whole: its use, its files outside with how many were cut, what was lost;
  4. a step's log from a place in it onward, so a log that grows is read in parts;
  5. for a run going on, a way to learn that a step began or ended without reading the
     run again from the start.
  Each answer says the schema it was read from, and says "I do not know this schema"
  where that is so, as a value and not as a failure of the whole answer.

Whether that reader is a library nixmon is built with or a command it starts is not
settled. A library keeps the first rule as it was written and ties nixmon to one version
of provable's records. A command reads whatever the machine's provable wrote, and means
nixmon starts a process. This design prefers the library, with the schema check above,
and asks the owner.

## The window

Iced, as the other Linux program of this family uses it: tests that run with no screen,
a list that draws only the rows in view, text that can be selected. What is copied from
there is copied with its licence and its notice; code is shared in a crate of its own
only when both programs need the same code.

The checks change with the program. The machine tests go with the daemon. In their place:
tests of each view with no screen, against records kept in the repository, one for each
gap in the table above.

## Open questions for the owner

1. May nixmon start provable's command to read with, or does "starts no process" stand
   as written?
2. Does step 3 belong here? It is a monitor of the machine and owes nothing to provable.
3. Should the name stay? nixmon was named for a monitor in the kernel.
