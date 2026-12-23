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
    told = json.loads(machine.succeed("cat /tmp/stranger.jsonl"))
    assert told["ready"] is False and "could not be reached" in told["why"], told

with subtest("a real run of provable is observed"):
    machine.succeed("su - asker -c 'cp -rL /etc/nixmon_fixture fixture && chmod -R u+w fixture'")
    print(
        machine.succeed(
            "su - asker -c 'cd fixture && provable prove --observer /run/current-system/sw/bin/nixmon-observe 2>&1'"
        )
    )
    step = json.loads(machine.succeed("cat /home/asker/fixture/.provable/runs/*/steps/*_step.json"))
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
        for line in machine.succeed("cat /home/asker/fixture/.provable/runs/*/observed.jsonl").splitlines()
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
    copied = [json.loads(line) for line in machine.succeed("cat /tmp/copied.jsonl").splitlines()]
    sources = [line for line in copied if line["kind"] == "open" and line["path"] == "/mnt/shared/source"]
    print(sources)
    # Once by the copy that shares blocks, and once by the copy the kernel makes.
    assert len(sources) == 2 and all(line["mode"] == "r" and "ok" not in line for line in sources), sources
    assert copied[-1]["ended"] == "lease", copied[-1]

with subtest("a watch that asks what the tree uses is told how long it ran"):
    # A loop that holds a processor for two seconds, and a second that runs beside it for
    # one. The lease is held a little longer than both.
    machine.succeed(
        "su - asker -c '"
        "(sleep 5 | nixmon-observe --usage --root $$ --out /tmp/used.jsonl &) ; "
        "until grep -q ready /tmp/used.jsonl 2>/dev/null; do sleep 0.1; done; "
        "timeout 2 sh -c \"while :; do :; done\" & timeout 1 sh -c \"while :; do :; done\" ; wait; "
        "until grep -q observed /tmp/used.jsonl; do sleep 0.1; done'"
    )
    used = [json.loads(line) for line in machine.succeed("cat /tmp/used.jsonl").splitlines()]
    print([line for line in used if line["kind"] in ("observer", "usage", "observed")])
    assert "usage" in used[0]["covers"], used[0]
    assert used[0]["usage"]["every_ms"] == 1000, used[0]
    lines = [line for line in used if line["kind"] == "usage"]
    # Said as it goes, not only at the end.
    assert len(lines) >= 2, lines
    # And as it happens: a loop that holds a processor is counted while it holds it. In the
    # first second both loops ran, each on a processor of its own.
    assert 1_600_000 <= lines[0]["cpu_us"] <= 2_300_000, lines[0]
    tree = sum(line["cpu_us"] for line in lines)
    # Three seconds of loops, and little else: the shells and the waiting cost almost nothing.
    assert 2_700_000 <= tree <= 3_600_000, tree
    for line in lines:
        # The tree's time is part of the machine's, and no more than every processor for
        # the whole stretch.
        assert line["cpu_us"] <= line["machine_cpu_us"] <= 2 * 1000 * line["over_ms"] + 100_000, line
        # The processes' times are the tree's, but for a stretch that ended as they were read.
        assert abs(sum(ran for _, ran in line["pids"]) - line["cpu_us"]) <= 20_000, line
    # Each loop is a process of its own, with its own time.
    each = {}
    for line in lines:
        for process, ran in line["pids"]:
            each[process] = each.get(process, 0) + ran
    loops = sorted(ran for ran in each.values() if ran > 500_000)
    assert len(loops) == 2 and 800_000 <= loops[0] <= 1_300_000 and 1_700_000 <= loops[1] <= 2_300_000, each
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
    plain = [json.loads(line) for line in machine.succeed("cat /tmp/copied.jsonl").splitlines()]
    assert "usage" not in plain[0]["covers"] and "usage" not in plain[0], plain[0]
    assert not [line for line in plain if line["kind"] == "usage"]
