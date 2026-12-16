/* SPDX-License-Identifier: (GPL-2.0-only OR MIT) */
/*
 * A record as the programs in the kernel send it to the daemon. `src/record.rs` reads the
 * same layout, and a test there holds the two to each other.
 */
#ifndef NIXMON_H
#define NIXMON_H

#define NIXMON_FORK 1
#define NIXMON_EXEC 2
#define NIXMON_EXIT 3
#define NIXMON_OPEN 4
#define NIXMON_OPEN_FAILED 5
#define NIXMON_LOOK 6
#define NIXMON_LOOK_FAILED 7

/* The places of a processor's two counts of time (`busy`). */
#define NIXMON_BUSY_ALL 0
#define NIXMON_BUSY_TREE 1

/* How long a process of the tree has run, and when it was first seen to. */
struct nixmon_ran {
	__u64 ns;
	__u64 born_ns;
};

/* What runs on a processor now: since when, which process, and whether it is the
 * processor's idle task. `began_ns` is nothing until the first switch that is seen. */
struct nixmon_running {
	__u64 began_ns;
	__u32 process;
	__u32 idle;
};

/* The path is whole: the kernel's own, or a walk that arrived at the process's root. */
#define NIXMON_WHOLE 1
/* The file is among another's mounts: its path is its name there. */
#define NIXMON_ELSEWHERE 2

/* The most bytes of a name or of a path the kernel gave. */
#define NIXMON_NAME 4096
/* The most bytes of one part of a path. */
#define NIXMON_PART 256
/* The room after the record for a name and a walk. */
#define NIXMON_DATA 8192
/* The most steps of a walk from a file to the root. */
#define NIXMON_STEPS 128

#define NIXMON_AT_FDCWD -100

struct nixmon_record {
	__u64 ktime_ns;   /* when, by the clock that does not go back */
	__u32 kind;
	__u32 pid;        /* the process, not the thread */
	__u32 other;      /* fork: the process that made it. open: the flags of the open */
	__s32 result;     /* an open that failed: the error, negative */
	__u32 flags;
	__u32 name_bytes; /* a name or a path, with its end */
	__u32 walk_bytes; /* then names from the file up to the root, each with its end */
	__u32 unused;
};

#endif
