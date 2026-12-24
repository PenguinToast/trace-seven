"""Sample a slow docker-container builder before Actions times out its foreground step."""

from collections import Counter
from decimal import Decimal
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time


PROFILE = "http://127.0.0.1:6060/debug/pprof/goroutine?debug=2"
STATS = "{{.CPUPerc}} {{.MemUsage}} | {{.BlockIO}} | {{.NetIO}} | {{.PIDs}}"


def docker(probe, *args):
    # Neither raw profiles nor Docker errors belong in a release log.
    try:
        result = subprocess.run(["docker", *args], check=True, timeout=8,
                                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        return result.stdout.decode("utf-8", errors="replace").strip()
    except (OSError, subprocess.SubprocessError) as error:
        print(f"BuildKit {probe} unavailable ({type(error).__name__}).")
        return ""


def stacks(profile):
    """Group identical waits. Keep Go symbols and line numbers, never arguments or paths."""
    groups = Counter()
    for block in profile.split("\n\n"):
        header = re.match(r"goroutine \d+ \[([A-Za-z0-9 ,()_-]+)\]:\n", block)
        if not header:
            continue
        frames = re.findall(
            r"^([\w./-]+(?:\(\*?[\w.\[\]]+\)\.[\w.]+)?(?:\[\.\.\.\])?)\(.*\)\n"
            r"\t[^\n]+\.go:(\d+)\b", block, re.MULTILINE | re.ASCII)
        if frames:
            groups[header[1], tuple(frames)] += 1
    return groups


def cache_bytes(value):
    # Some Buildx releases emit bytes. v0.38.1 uses Docker's HumanSize
    # formatter even for JSON, with four significant digits and SI units.
    if type(value) is int and value >= 0:
        return value
    if not isinstance(value, str):
        raise ValueError
    if re.fullmatch(r"[0-9]{1,19}", value):
        return int(value)
    match = re.fullmatch(r"([0-9]{1,4}(?:\.[0-9]{1,4})?)([kMGTPEZY]?B)", value)
    if not match:
        raise ValueError
    power = ("B", "kB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB").index(match[2])
    return int(Decimal(match[1]) * 1000**power)


def cache_usage(builder):
    # Cache mounts survive ordinary layer pruning. Keep descriptions, paths
    # and instructions out of Actions logs, even for unexpected record types.
    records = docker("cache usage", "buildx", "du", "--builder", builder, "--format=json")
    sizes, counts = Counter(), Counter()
    skipped = 0
    for line in records.splitlines():
        try:
            row = json.loads(line)
            if type(row["Shared"]) is not bool:
                raise ValueError
            if row["Shared"]:
                continue
            kind = row["Type"]
            if kind not in ("regular", "exec.cachemount", "source.local", "source.git.checkout"):
                kind = "other"
            sizes[kind] += cache_bytes(row["Size"])
            counts[kind] += 1
        except (KeyError, TypeError, ValueError, RecursionError):
            skipped += 1
    if skipped:
        print(f"BuildKit cache totals incomplete ({skipped} unrecognized records).")
    for kind in sorted(sizes):
        print(f"Builder private cache {kind}: {counts[kind]} records, about {sizes[kind] // 1024**2} MiB")


def sample(container, minute):
    profile = docker("profile", "exec", container, "/bin/busybox", "wget",
                     "-Y", "off", "-T", "5", "-qO-", PROFILE)
    groups = stacks(profile)
    if not groups:
        print("::warning::No readable BuildKit stacks. Check the builder's loopback profiler.")
    else:
        print(f"BuildKit at {minute} min: {sum(groups.values())} goroutines, {len(groups)} distinct stacks.")
    # Verify the profiler and establish baseline counters even on fast builds.
    if minute:
        for (state, frames), count in groups.items():
            print(f"  {count}x [{state}] " + " <- ".join(f"{name}:{line}" for name, line in frames))
    stats = docker("stats", "stats", "--no-stream", "--format", STATS, container)
    if re.fullmatch(r"[0-9.KkMGTiB% /|]+", stats):
        print(f"Builder CPU, memory | disk I/O | network I/O | processes: {stats}")
    disk = docker("disk", "exec", container, "df", "-Pk", "/var/lib/buildkit")
    if disk:
        fields = disk.splitlines()[-1].split()
        if len(fields) >= 6 and fields[-3].isdigit():
            print(f"Builder cache free: {int(fields[-3]) // 1024} MiB")
    print(f"Runner workspace free: {shutil.disk_usage('.').free // 1024**2} MiB")


def monitor():
    container = f"buildx_buildkit_{os.environ['CI_BUILDER']}0"
    start = time.monotonic()
    cache_usage(os.environ["CI_BUILDER"])
    for minute in (0, 12, 14):
        time.sleep(max(0, start + minute * 60 - time.monotonic()))
        sample(container, minute)


if __name__ == "__main__":
    # Actions stops the background step as soon as the foreground action ends.
    for sig in (signal.SIGINT, signal.SIGTERM):
        signal.signal(sig, lambda *_: sys.exit(0))
    monitor()
