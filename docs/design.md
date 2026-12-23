# What nixmon is meant to be

nixmon is the program a person opens on a Linux machine to see what provable recorded
there, and what the machine itself is doing.

## The parts

provable has a collector of its own for Linux. It follows a run's processes in the
kernel and counts each step's time and energy, with the privilege that needs. Two
programs doing that is one too many, so the work is divided:

- **provable gathers, records and judges.** The collector, the lines it writes and the
  records of a run are provable's.
- **nixmon shows.** It holds no privilege and asks for none.

## The rules

- **It shows and never controls.** It changes nothing it shows: it starts no run, stops
  none, admits nothing, deletes no record. It starts no process at all. What it cannot
  read as the person who opened it, it does not show.
- **One at a time.** A second nixmon for the same person does not open a second window;
  the program itself holds to that.
- **It says what it could not see.** A reading that was lost, late, cut short or never
  taken is drawn as that. It is never drawn as nothing, and never as zero. A picture
  breaks this rule more easily than a line of text does, so each gap a view can have is
  named with the view.

## The runs

A window of the runs of the repositories on this machine.

- **The repositories** that have run here, and for each how its checks last ended.
- **The runs**: those going on and the recent ones, newest first. For each: the command
  that began it, when, how long, how it ended.
- **A run's steps**, in order: the check, how it ended and why, why it ran again where a
  pass was there, when it began and how long it took.
- **A step's use**: its time on the processors, its energy with how that was reckoned and
  the whole it is a part of, the files it reached outside its key, and what the collector
  lost while it ran.
- **A step's log**, as text that can be selected.

Each gap is drawn apart from the others:

| Gap | What is shown |
|---|---|
| The run was not watched (no collector, or it was stopped) | "not watched", with why if the record says |
| The step was watched and records were lost | the count lost, beside every figure it bears on |
| Energy is not counted on this machine | "not counted"; no figure |
| A list in the record was cut short | how many more there were |
| The run's raw file was not kept (it was large) | "not kept" |
| A run began and never said it ended, and its process is gone | "ended without saying" |
| A record of a schema this nixmon does not know | "a record nixmon cannot read", with the schema's name |
| A record that is damaged | "damaged" |
| The run's records were removed since | "removed" |

The window of runs does not:

- act: run a check again, admit, stop a run;
- show other machines, only what is recorded on this one;
- show deployments, takes, targets or channels;
- draw figures over many runs;
- search.

## The machine

Processors by core, memory, disks, the network, graphics, temperatures: read from
`/proc`, `/sys` and `hwmon`, without privilege, and only while the window that shows
them is visible.

What a person may not read is said, not guessed. Where the processor's energy counters
are root's alone or need a capability, nixmon has no figure for the machine's power and
shows "not readable", unless provable's collector offers the figure to one who only
reads.

## What processes do, as it happens

The live view of a tree of processes, from provable's collector, for a collector that
answers a window without turning a run away.

## What a step says of itself

Everything above is seen from outside a process: what it opened, how long it ran, what
it drew. None of it knows what the program was doing. A program can say that itself, and
many do: in Rust the common libraries speak through one interface (`tracing`: a stretch
of work with its beginning, its end and what it is part of, and things that happened,
each with named values), and older ones through another (`log`). The language's own
library defines neither; they are what the crates agreed on.

What only the program can say:

- **Why time passed.** Which request, query, file or test a stretch of time was for, and
  which stretch it was part of.
- **Time it spent waiting inside itself**, on a lock or for another task, which uses no
  processor and asks the kernel nothing.
- **Its own counts.** Requests served, cache hits, rows read, the length of a queue.
- **What it decided.** A retry, a fallback, an error it handled and went on from.
- **What ties work together across processes** that are not parent and child.

provable gathers it and keeps it with the step. nixmon shows it beside the step's time
and energy: where the step's time went by the program's own account, laid against what
the kernel saw.

The third rule bears on it twice. What a program says is its own word and is drawn apart
from what was measured. And what was said and not kept (dropped because the way in was
full, or cut because it was too much) is counted and shown.

## How it reads

nixmon reads through what provable supports and parses none of provable's files by
itself. A file's layout is provable's to change; a reader that guessed it would one day
show a wrong figure with nothing to say so.

- **What there is, and that something changed:** the status file provable keeps for the
  machine, which lists every repository that has run and is replaced whole at each
  change. nixmon watches that file and the folder of a run it shows. It polls nothing on
  a clock.
- **A run's steps and a step's use:** provable's reader, a library nixmon is built with.
  A value nixmon shows has a type the library gives it; nixmon picks no field out of a
  record by its name.

Being built with the reader ties nixmon to one version of provable's records. A record
of a later form than nixmon knows is one of the gaps above, and is shown as that.

## The window

Iced, as the other Linux program of this family uses it: tests that run with no screen,
a list that draws only the rows in view, text that can be selected. What is copied from
there is copied with its licence and its notice; code is shared in a crate of its own
only when both programs need the same code.

Each view is tested with no screen against records kept in the repository, with one test
for each gap the view can have.
