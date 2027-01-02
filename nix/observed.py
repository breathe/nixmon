import json

machine.wait_for_unit("nixmon.service")
machine.wait_for_file("/run/nixmon/observe.sock")

with subtest("the kernel takes the programs from a daemon with two capabilities and no more"):
    print(machine.succeed("journalctl -u nixmon --no-pager"))
    machine.succeed("journalctl -u nixmon --no-pager | grep -F 'the kernel took the programs'")
    pid = machine.succeed("systemctl show -p MainPID --value nixmon").strip()
    status = machine.succeed(f"cat /proc/{pid}/status")
    held = {line.split(":")[0]: line.split(":")[1].strip() for line in status.splitlines() if ":" in line}
    # CAP_PERFMON is 38 and CAP_BPF 39.
    assert int(held["CapEff"], 16) == (1 << 38) | (1 << 39), held["CapEff"]
    assert int(held["CapBnd"], 16) == (1 << 38) | (1 << 39), held["CapBnd"]
    assert held["Uid"].split()[0] != "0", held["Uid"]

def first(record, name):
    """The first thing named `name` anywhere in a record."""
    if isinstance(record, dict):
        if name in record:
            return record[name]
        record = list(record.values())
    if isinstance(record, list):
        for part in record:
            found = first(part, name)
            if found is not None:
                return found
    return None


def contents_of(files):
    """What `files` hold, read through the folder the machine shares with the test. A
    command's output comes over the machine's console, which loses parts of it when the host
    is busy."""
    name = f"read-{len(list(machine.shared_dir.iterdir()))}"
    machine.succeed(f"cat {files} > /tmp/shared/{name}")
    return (machine.shared_dir / name).read_text()


def attached():
    """The tracing programs attached in the kernel now, whoever attached them."""
    links = json.loads(machine.succeed("bpftool -j link show"))
    return [link for link in links if link.get("type") in ("tracing", "raw_tracepoint")]


with subtest("nothing of nixmon's runs in the kernel while no tree is followed"):
    # What the system itself attaches is there before any run, and nixmon adds nothing.
    machine.succeed("systemctl stop nixmon")
    without = attached()
    machine.succeed("systemctl start nixmon")
    machine.wait_for_file("/run/nixmon/observe.sock")
    assert attached() == without, (attached(), without)

with subtest("a second daemon does not start"):
    said = machine.fail("nixmond --socket /run/nixmon/observe.sock 2>&1")
    assert "another nixmon runs" in said, said
    machine.succeed("systemctl is-active nixmon")

with subtest("one who is not of the group cannot ask"):
    machine.succeed(
        "su stranger -c 'nixmon-observe --root $$ --out /tmp/stranger.jsonl < /dev/null'"
    )
    told = json.loads(contents_of("/tmp/stranger.jsonl"))
    assert told["ready"] is False and "could not be reached" in told["why"], told

with subtest("a real run of provable is observed"):
    machine.succeed("su - asker -c 'cp -rL /etc/nixmon_fixture fixture && chmod -R u+w fixture'")
    print(
        machine.succeed(
            "su - asker -c 'cd fixture && provable prove --observer /run/current-system/sw/bin/nixmon-observe 2>&1'"
        )
    )
    step = json.loads(contents_of("/home/asker/fixture/.provable/runs/*/steps/*_step.json"))
    print(json.dumps(step, indent=1))
    observed = step["output"]["observed"]
    assert observed["observer"] == "nixmon", observed
    assert observed["covers"] == ["fork", "exec", "exit", "open", "look"], observed
    assert observed["follows"] == ["descendants"], observed
    # The proof: a file named `probe_` and 234 letters, in the run's folder, whole.
    assert observed["proven_path_bytes"] > 240, observed
    assert observed["processes"] >= 1 and observed["opens"] >= 4, observed
    assert not observed["lost"] and not observed["behind"], observed
    assert observed.get("unread", 0) == 0, observed
    paths = {path: how for path, how in observed["paths"]}
    # A file of the machine's own, outside the store and the step's folders.
    assert "r" in paths.get("/etc/group", ""), paths
    # Nothing in the store is listed: a link into it is reported as the file it leads to.
    assert not [path for path in paths if "-" in path.split("/")[1][:33] and len(path.split("/")[1]) > 33], paths
    # Asked about and not opened.
    assert observed["looks"] > 0, observed
    assert "s" in paths.get("/etc/passwd", ""), paths

with subtest("nixmon wrote each thing the step did, and ended with the lease"):
    lines = [
        json.loads(line)
        for line in contents_of("/home/asker/fixture/.provable/runs/*/observed.jsonl").splitlines()
    ]
    kinds = {line["kind"] for line in lines}
    assert {"observer", "fork", "exec", "exit", "open", "look", "mark", "observed"} <= kinds, kinds
    assert "lost" not in kinds, [line for line in lines if line["kind"] == "lost"]
    assert lines[-1]["ended"] == "lease" and lines[-1]["lost"] == 0, lines[-1]
    opens = [line for line in lines if line["kind"] == "open"]
    for line in opens[:40]:
        print(line)
    # The step's script was started by its whole name, and so was the program it started.
    programs = [line["path"] for line in lines if line["kind"] == "exec"]
    print(programs)
    assert any(path.endswith("/step.sh") or path.endswith("/sh") or "/bash" in path for path in programs), programs
    assert any(path.endswith("/bin/env") or "coreutils" in path for path in programs), programs
    assert all(path.startswith("/") for path in programs), programs
    # A file asked for from the folder the step ran in is placed under that folder.
    below = [line for line in opens if line["path"].endswith("/below/absent")]
    assert below and below[0]["ok"] is False and below[0]["errno"] == 2, below
    assert below[0]["path"].startswith("/") and "resolved" not in below[0], below
    assert below[0]["as_asked"] is True, below
    # A step's own files are written under the folder provable knows the step by: the
    # folder the step ran in, by the machine's own name for it.
    folder = first(step, "directory")
    print("the step ran in", folder)
    looks = [line for line in lines if line["kind"] == "look"]
    # Of the machine's, looked for and not there: by the name as it was asked, since no file
    # was there to follow a link to. Read here and not in provable's record, which counts
    # such reads and does not list them where a step is not shown that part of the machine.
    for path, kind in (("/etc/nixmon_absent", opens), ("/etc/nixmon_looked", looks)):
        absent = [line for line in kind if line["path"] == path]
        assert absent and absent[0]["ok"] is False and absent[0]["errno"] == 2, (path, absent)
        assert absent[0]["as_asked"] is True, (path, absent)
    read = [line for line in opens if line["path"] == folder + "/word.txt"]
    asked = [line for line in looks if line["path"] == folder + "/word.txt"]
    assert read and "ok" not in read[0] and "resolved" not in read[0], (read, folder)
    assert asked and "ok" not in asked[0] and "resolved" not in asked[0], (asked, folder)
    # A file asked about under a folder that is not there: the whole name asked for, as
    # asked. The kernel does not say which part was missing.
    partway = [line for line in looks if line["path"].endswith("/no_folder/deeper/file")]
    assert partway and partway[0]["ok"] is False and partway[0]["errno"] == 2, partway
    assert partway[0]["as_asked"] is True and "resolved" not in partway[0], partway
    assert partway[0]["path"] == folder + "/no_folder/deeper/file", partway
    # What the step wrote, and how.
    wrote = [line for line in opens if line["path"].endswith("/written.txt")]
    assert wrote and wrote[0]["mode"] == "w" and "ok" not in wrote[0], wrote
    # Every open the step's own programs made has a whole path. What is not whole is of
    # the program that confines the step, while it makes the step's mounts: it opens files
    # of /proc through a folder it held from before it had mounts of its own, and a path
    # among another's mounts is not said to be one here.
    runs = {}
    unplaced = []
    for line in lines:
        if line["kind"] == "fork":
            runs[line["pid"]] = runs.get(line["ppid"], "")
        elif line["kind"] == "exec":
            runs[line["pid"]] = line["path"]
        elif line["kind"] in ("open", "look") and line.get("resolved") is False:
            unplaced.append((runs.get(line["pid"], ""), line["kind"], line["path"], line["why"]))
    print(sorted(set(unplaced)))
    assert all(
        program.endswith("/bwrap") and why == "other_mounts" for program, kind, path, why in unplaced
    ), unplaced
    assert any(path.startswith("/proc/") for program, kind, path, why in unplaced), unplaced

with subtest("nothing is followed once the run is over"):
    machine.succeed("systemctl is-active nixmon")
    assert attached() == without, (attached(), without)
    machine.succeed("su - asker -c 'cd fixture && provable prove --recheck --observer /run/current-system/sw/bin/nixmon-observe 2>&1'")

with subtest("a file copied without a byte of it being read is still seen to be opened"):
    # A filesystem that can give a copy the same blocks as its source: the copy is made by
    # the kernel, and the program that asks for it reads nothing.
    machine.succeed(
        "truncate -s 256M /var/blocks && mkfs.btrfs -q /var/blocks && mkdir -p /mnt/shared"
        " && mount -o loop /var/blocks /mnt/shared && chown asker /mnt/shared"
    )
    machine.succeed(
        "su - asker -c 'cd /mnt/shared && echo data > source && "
        "(sleep 4 | nixmon-observe --root $$ --out /tmp/copied.jsonl &) ; "
        "until grep -q ready /tmp/copied.jsonl 2>/dev/null; do sleep 0.1; done; "
        "cp --reflink=always source cloned && cp --reflink=never source copied && "
        "until grep -q observed /tmp/copied.jsonl; do sleep 0.1; done'"
    )
    copied = [json.loads(line) for line in contents_of("/tmp/copied.jsonl").splitlines()]
    sources = [line for line in copied if line["kind"] == "open" and line["path"] == "/mnt/shared/source"]
    print(sources)
    # Once by the copy that shares blocks, and once by the copy the kernel makes.
    assert len(sources) == 2 and all(line["mode"] == "r" and "ok" not in line for line in sources), sources
    assert copied[-1]["ended"] == "lease", copied[-1]

with subtest("a watch that asks what the tree uses is told how long it ran"):
    # A loop that holds a processor until it is told to stop, and then writes what the
    # kernel itself counted for it, and how long it had been. What nixmon says of a loop is
    # held between the two, and not against how long the loop was meant to run: how much
    # of that a loop is given a processor depends on what else the machine under this one
    # is doing. With that machine at rest the two are close.
    machine.succeed(
        "cat > /tmp/loop.sh <<'EOF'\n"
        "#!/bin/sh\n"
        "name=$1\n"
        'echo $$ > "$name.pid"\n'
        "stopped() {\n"
        '    times > "$name.times"\n'
        "    read -r up _ < /proc/uptime\n"
        "    read -r stat < /proc/$$/stat\n"
        "    set -- $stat\n"
        '    echo "$up ${22}" > "$name.been"\n'
        "    exit 0\n"
        "}\n"
        "trap stopped TERM\n"
        "while :; do :; done\n"
        "EOF\n"
        "chmod 755 /tmp/loop.sh"
    )
    # One loop is stopped after two seconds, and a second that runs beside it after one.
    # The lease is held a little longer than both.
    machine.succeed(
        "su - asker -c '"
        "(sleep 5 | nixmon-observe --usage --root $$ --out /tmp/used.jsonl &) ; "
        "until grep -q ready /tmp/used.jsonl 2>/dev/null; do sleep 0.1; done; "
        "timeout 2 /tmp/loop.sh /tmp/two & timeout 1 /tmp/loop.sh /tmp/one ; wait; "
        "until grep -q observed /tmp/used.jsonl; do sleep 0.1; done'"
    )
    used = [json.loads(line) for line in contents_of("/tmp/used.jsonl").splitlines()]
    print([line for line in used if line["kind"] in ("observer", "usage", "observed")])
    assert "usage" in used[0]["covers"], used[0]
    assert used[0]["usage"]["every_ms"] == 1000, used[0]
    lines = [line for line in used if line["kind"] == "usage"]
    # Said as it goes, not only at the end.
    assert len(lines) >= 2, lines
    tree = sum(line["cpu_us"] for line in lines)
    for line in lines:
        # The tree's time is part of the machine's, and no more than every processor for
        # the whole stretch.
        assert line["cpu_us"] <= line["machine_cpu_us"] <= 2 * 1000 * line["over_ms"] + 100_000, line
        # The processes' times are the tree's, but for a stretch that ended as they were read.
        assert abs(sum(ran for _, ran in line["pids"]) - line["cpu_us"]) <= 20_000, line

    def loop(name):
        # A loop's process, and in microseconds what the kernel counted for it and how long
        # it had been, both as it was told to stop. `times` says first what the shell itself
        # used, as minutes and seconds. The machine says how long it has been up in seconds,
        # and when a process began in hundredths of one.
        process = int(machine.succeed(f"cat /tmp/{name}.pid"))
        own = machine.succeed(f"cat /tmp/{name}.times").splitlines()[0]
        spent = [part.rstrip("s").split("m") for part in own.split()]
        counted = sum(round((60 * int(minutes) + float(seconds)) * 1_000_000) for minutes, seconds in spent)
        up, began = machine.succeed(f"cat /tmp/{name}.been").split()
        return process, counted, round(float(up) * 1_000_000) - int(began) * 10_000

    loops = [loop("one"), loop("two")]
    print(loops)
    for process, counted, been in loops:
        said = sum(ran for line in lines for told, ran in line["pids"] if told == process)
        # Each loop is a process of its own, with its own time: no less than the kernel
        # counted for it, which leaves out what the machine underneath took away, and no
        # more than the loop had been, with what it took to write that down and to end.
        assert counted - 2_000 <= said <= been + 120_000, (process, said, counted, been)
        # The loop did run: were it not so, the first of these would hold of anything said.
        assert counted > 0, (process, counted)
    # And as it happens: the loop that ran through more than one stretch is counted in more
    # than one line, while it holds its processor and not when it ends.
    long = [ran for line in lines for told, ran in line["pids"] if told == loops[1][0]]
    assert len(long) >= 2 and long[0] > 0, long
    # The tree's time is the loops' and that of what ran beside them (the shells, and what
    # waited for the lease to end), whose cost is the machine's to set.
    assert sum(counted for _, counted, _ in loops) <= tree + 2_000, (loops, tree)
    # This machine has no counter of energy, or says how the tree's is reckoned.
    energy = used[0]["usage"]["energy"]
    assert energy in ("none", "package", "cores"), used[0]
    if energy == "none":
        assert all("energy_uj" not in line and "package_uj" not in line for line in lines), lines
    else:
        assert all(line["energy_uj"] <= line.get("cores_uj", line.get("package_uj")) for line in lines), lines
    assert used[-1]["ended"] == "lease", used[-1]
    assert attached() == without, (attached(), without)

with subtest("a watch that does not ask is told nothing of it"):
    plain = [json.loads(line) for line in contents_of("/tmp/copied.jsonl").splitlines()]
    assert "usage" not in plain[0]["covers"] and "usage" not in plain[0], plain[0]
    assert not [line for line in plain if line["kind"] == "usage"]
