# nixmon as an observer

provable asks an observer for one thing: of the processes of a step, which files they
opened and which programs they started. It starts the observer itself, proves it before
believing it, and reads what it writes. This says how nixmon answers. A statement here is
of what the code does and a test holds; what is not built is said to be not built.

## How a run is watched

1. provable starts `nixmon-observe --root PID --out FILE --under DIR …` as the user, with a
   pipe on its standard input. `PID` is provable itself.
2. `nixmon-observe` connects to the daemon's socket and names the process.
3. The daemon checks that the process is the asker's own (the system says which user is at
   the other end of the socket; root may ask for any), attaches its programs in the
   kernel, and answers with its first line.
4. From then on the daemon writes a line for each thing the tree does, as it happens, and
   `nixmon-observe` writes them to `FILE`.
5. When the pipe closes, the daemon detaches its programs, writes what still waits and its
   last line, and both end.

While no tree is followed, nothing of nixmon's runs in the kernel.

## The lines

One JSON object to a line.

| Line | When |
|---|---|
| `{"kind":"observer","name":"nixmon","version":…,"ready":true,"covers":["fork","exec","exit","open","look"],"follows":["descendants"]}` | First. Or `"ready":false` with `"why"`, and nothing after it. |
| `{"kind":"fork","at_ms":…,"pid":…,"ppid":…}` | A new process in the tree. Threads are not processes and are not written. |
| `{"kind":"exec","at_ms":…,"pid":…,"path":…}` | A process runs a program. |
| `{"kind":"exit","at_ms":…,"pid":…}` | A process is over: its last thread ended. |
| `{"kind":"open","at_ms":…,"pid":…,"mode":"r"\|"w"\|"rw","path":…}` | A file was opened, or an open failed. What is said of the path is below. |
| `{"kind":"look","at_ms":…,"pid":…,"path":…}` | A file was asked about by its name and not opened: whether it is there, what it is, where a link leads. |
| `{"kind":"mark","at_ms":…}` | Everything that happened before `at_ms` has been written. |
| `{"kind":"lost","at_ms":…,"records":N}` | The kernel dropped `N` records, or one could not be read. |
| `{"kind":"expiring","at_ms":…,"in_s":N}` | The watch will stop of its own accord in `N` seconds unless renewed. |
| `{"kind":"observed","from_ms":…,"to_ms":…,"events":N,"lost":N,"ended":…}` | Last. `ended` is why. |

What an `open` or a `look` says of its path, after the path:

| Said | Meaning |
|---|---|
| nothing | The file was opened or found, and the path is its own. |
| `"ok":false,"errno":N` | It was not opened, or not found. |
| `"as_asked":true` | The path is the name as it was asked for, from the folder it was asked from. No file was there to ask the kernel about, so a link along the name was not followed: the file meant may be another. |
| `"resolved":false,"why":…` | The path is not whole. `why` says in what way (below). |

A mark is written when the daemon looks and finds nothing waiting: once after the tree
last did anything, once more a second later, and not again until the tree does something.
A reader that waits for something later than a step's end is then not left waiting on a
tree with no more to say, and a quiet tree does not fill the file. A mark's time is 2 ms
before the look, since a record's time is taken a moment before the record is written.

`pid` is the process's number as the machine's first process namespace has it, which is
what provable's own number is. `at_ms` is milliseconds since 1970, from the kernel's time
of the event.

`ended` is one of:

| `ended` | Meaning |
|---|---|
| `lease` | The run closed its lease. |
| `backstop` | The lease was held and not renewed for 180 seconds. A run that is alive renews each minute. |
| `stopped` | The daemon was told to stop. |
| `died` | The daemon was gone before it said its last line. `nixmon-observe` writes this one in its place, with no counts: how much was watched is not known. |

## When a path is whole

| What | Where the path comes from | Whole |
|---|---|---|
| A file that was opened | The kernel's own path of the open file, taken at the open (`bpf_d_path`). Links are already followed. Up to 4096 bytes. | Yes, when the file is among the process's own mounts. |
| A program that was started | The file the kernel opened for it, walked from the file up to the process's root. For a script this is its interpreter; the script is among the opens. | When the walk arrives at the root. Otherwise the name the process gave is written. |
| A file asked about and found | The file, walked from it up to the process's root. A question that does not follow a last link (what a link is, where it leads) gives the link. | When the walk arrives at the root and the file is among the process's own mounts. |
| An open that failed, or a file asked about and not found, by a name from the root | The name as asked for, cleaned by its words alone (`.`, `..` and empty parts). | Placed, and `as_asked`. |
| The same, by a name from a folder | The folder (the one the process is in, or the one it named by a descriptor), walked to the process's root in the kernel, then the name, cleaned the same way. | Placed and `as_asked` when the folder's walk arrives at the root. |

**A file that was not opened or not found has the path that was asked for.** There is no
file to ask the kernel about. The path is the file's own name only when no part of the
name asked for is a link, and that cannot be known of a file that is not there. So it is
written with `"as_asked":true`: it is what a step looked for, placed as far as it can be,
and not passed off as the file meant.

A path is as the process sees it. A step that provable confines sees the machine's files at
their own names, so these are the machine's names.

What is written with `"resolved":false`, and the `why` of each:

| `why` | The path written | When |
|---|---|---|
| `other_mounts` | The file's name among the mounts it is in. | The file is among another's mounts, so that name may not be its name, or any name, among the process's own. The program that confines a step does this while it makes the step's mounts: it opens a few files of `/proc` through a folder it held from before it had mounts of its own. |
| `walk_cut` | The names the walk passed, which start nowhere. | The walk did not arrive: more than 128 folders deep, over 8192 bytes, or a file under no root. |
| `no_place` | The kernel's name for it. | What was opened has no place under the root (a pipe). |
| `folder_unknown` | The name as it was asked for. | The folder a name was asked from could not be told. |
| `no_name` | Empty. | The name asked for could not be read. |
| `not_text` | As near as text allows. | The path is not text. |

A reader that only counts what could not be placed needs none of this. One that wants to
know what a sandbox does while it sets itself up can read it from the `why` and the
program that made the open.

## What the tree uses

Asked with `--usage`, `nixmon-observe` has the daemon say as well how long the tree ran on
the machine's processors and how much of the energy they drew is reckoned to be the
tree's. A watch that does not ask is told nothing of it and costs nothing more.

The first line then says so: `"covers"` has `"usage"` too, and
`"usage":{"every_ms":1000,"energy":"cores"|"package"|"none"}` says how often and how the
tree's energy is reckoned. Then, each second in which the tree ran, and once more when
the watch ends:

`{"kind":"usage","at_ms":…,"over_ms":…,"cpu_us":…,"machine_cpu_us":…,"energy_uj":…,"cores_uj":…,"package_uj":…,"pids":[[PID,US],…]}`

| Said | Meaning |
|---|---|
| `over_ms` | The stretch the line is of: since the counters were last taken. A stretch in which the tree did not run has no line, so the stretches of the lines do not add up to the watch. |
| `cpu_us` | How long the tree's tasks held a processor in the stretch, over every processor, in microseconds. Measured by the clock, from when a task takes a processor to when it leaves: the programs in the kernel count each such stretch when it ends, and the daemon adds the stretches that still go on when it reads. In a machine that runs under another this is more than the kernel's own count for the task (what `times` says), by what the machine underneath took the processor away for: measured with every processor of the one underneath busy, a loop the kernel counted 571 ms for was said to have held a processor for 964 ms. |
| `machine_cpu_us` | The same for every task on the machine but the idle ones. |
| `pids` | Each process of the tree that ran, with its time. A process that ended is in the line after its end, with its last moments. |
| `package_uj` | What the processor package says it drew in the stretch, in microjoules. Left out where the machine has no such counter. |
| `cores_uj` | What its cores say they drew, added up. Left out where cores are not counted apart. |
| `energy_uj` | The tree's part, reckoned. Left out where no energy is counted. |

**Time is measured and the tree's energy is not.** A processor says how much it drew and
never for whom. The tree's part is reckoned from its part of the time:

- `"energy":"cores"`: each core's energy is divided by who ran on that core. The tree is
  given the part of it that the tree's time on the core's processors is of all the time
  anything ran on them.
- `"energy":"package"`: the package's energy is divided the same way over every processor
  at once.
- `"energy":"none"`: the machine has no counter the daemon can read (a virtual machine has
  none). Time is still said.

What this reckoning does not know, and so does not say:

- What a core draws while nothing runs on it is given to nobody. Where cores are counted,
  what the package draws outside its cores (memory, graphics, what is shared) is in
  `package_uj` and in no part of `energy_uj`.
- Two tasks on the two processors of one core are each given the core's energy by their
  time, as though each drew the same in a moment. They do not.
- Work the kernel does for the tree in a task of its own (writing a file out later) is
  not the tree's time. Time spent in an interruption is the time of whatever task it
  interrupted.
- A machine with more than one package has nothing said of its packages.
- Graphics processors and everything outside the processor are not counted at all.

The energy counters are the ones the kernel offers as events (`power`, `power_core`),
which CAP_PERFMON lets the daemon read; it needs nothing it did not have. The machine
test holds what is said of time for each of two loops: no less than the kernel counted
for the loop, and no more than the loop had been. It runs in a virtual
machine, which has no energy counter: no test holds the reading of a real counter, and
what the reckoning does with counts is held by tests of its own.

The reading of real counters was tried by hand, on a machine whose cores each count
their energy (16 cores, 32 processors). Four loops that never rest, for three seconds:
each full second said 4.01 s of the tree's time, 54 J for the cores, 62 J for the
package, and 54 J of it the tree's. A cold `cargo build --release` of this repository,
10 s: 48.1 s of the tree's time of the 48.9 s anything ran, over 148 processes; 330 J for
the cores, 458 J for the package, 325 J of it the tree's. In every line the times of the
processes added up to the tree's within 56 µs.

When such a watch begins, the daemon runs for a moment on each processor in turn. The
kernel learns what runs on a processor when tasks switch there, and a processor that one
task holds may not switch for seconds; the daemon arriving is a switch, so the count
begins everywhere at once. This is the one thing nixmon does to what it watches: whatever
ran on a processor waits for as long as the daemon takes to arrive and leave.

The counts are several and are not read in one instant. They change only when tasks
switch, so the daemon reads them again, up to four times, until no task switched while it
read: what a line says was then all true at one moment. On a machine that switches too
often for that, a stretch that ended while the counts were read may be in the tree's time
and not yet in its process's. It is in the next line: nothing is lost over the watch.

While such a watch goes on, one more program runs in the kernel, at every switch of tasks
on the machine, whoever's: it adds to two counts and, for a task of the tree, a third.
That same build, three times each way: 9.87 to 9.97 s alone, 9.77 to 9.80 s watched,
9.87 to 10.01 s watched with what it uses said. The differences are within what one
build differs from the next. The daemon's own time for the build went from 0.11 s to
0.13 or 0.14 s. A machine that switches tasks far more often than a build does has not
been measured.

## What is not seen

- **A program the kernel passed over.** The kernel runs one of these programs once at a
  time on a processor. When a task is taken off a processor in the middle of one, and the
  task that follows there arrives at the same program, the kernel passes over it and
  counts that in a place of its own (`recursion_misses`). The daemon does not read that
  count, so an event lost this way has no `lost` line: here the third rule is not kept.
  How often it happens has not been measured.
- **A question asked of a file already open** (by its descriptor) is not a look: no name
  was asked for.
- **An open that only names a file** (`O_PATH`) and succeeds is written neither as an open
  nor as a look. One that fails is written as an open that failed.
- **More than questions are looks.** Every use of a name that does not open or make a
  file passes the same place in the kernel: changing into a folder, changing a file's
  mode or times. Each is written as a look at the file.
- **An open underneath another.** A filesystem made of others (an overlay, as a container
  has) opens the file underneath each file. That second open is of the same file, has no
  path the process could use, and is left out.
- **An open that the filesystem refused after the kernel's check passed** is written as an
  open that succeeded, and again as one that failed. This is rare (a device that is busy).
- **A program the system starts for a step**, which descends from nothing of the run's
  (`adopted`). The first line says `"follows":["descendants"]`, so a step is not read as
  having had none.
- **A process made in the instant the watch begins**, by one that was already there, may
  be missed. provable has started nothing yet at that moment.

## What the service needs

| Need | Why |
|---|---|
| `CAP_BPF` | To load programs and maps into the kernel. |
| `CAP_PERFMON` | The kernel asks it of programs that trace. |
| A user of its own, not root | It needs nothing else of the machine. |
| The machine's own process numbers and `/proc` | It is told a process by its number, and reads which processes already descend from it. |
| A folder under `/run`, and a group | For its socket and its lock. Members of the group may ask. |
| `bpf` and `perf_event_open` let through any filter of system calls | |

These two capabilities let a program read anything the kernel holds. They do not let it
write. The machine test runs the service with exactly these and checks that it holds no
more.

Who may ask for what: a member of the group may have a process of their own followed. What
they learn is what their own processes opened.

The kernel must describe its own types (`/sys/kernel/btf/vmlinux`) and have `bpf_loop`
(Linux 5.17). It is tested on the two kernels the flake's checks name.

## One daemon, one watch

- **One daemon.** It holds a lock on a file beside its socket for as long as it lives. A
  second finds it held, says so and ends. The system lets go of the lock when the process
  is gone, however it went.
- **One watch at a time.** A second asker is told so in its only line (`"ready":false`),
  at once. Nothing in the kernel requires this: unlike a machine with one trace buffer,
  other tracing tools are not shut out while nixmon watches. It is how much is built.

## What it costs

The kernel keeps the tree in a table and passes on only the tree's events, so the rest of
the machine is not read. Looks are more frequent than opens: the smallest of steps, a
shell script of ten lines, made 126 looks and 112 opens. Records wait in one buffer (64 MiB unless the service says
otherwise), held while the daemon runs: the daemon holds about 150 MiB of memory.

Measured once on one machine, the daemon as its service runs it, building this crate:

| Build | Time | Lines | Lost | The daemon's processor time |
|---|---|---|---|---|
| From nothing (`cargo build`, 32 processors) | 6.6 s | 65,039 (about 9,900 a second) | 0 | 0.12 s, under 2% of one processor |
| Already up to date | 0.03 s | 1,334 | 0 | below what the system counts (0.01 s) |

In the build that was up to date, every source file was looked at and none was opened:
the only files of the crate opened were `Cargo.toml`, `Cargo.lock` and one folder. What the
programs in the kernel cost the build itself has not been measured.
