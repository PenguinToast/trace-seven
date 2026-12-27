"""Compare local Node and Bun on identical offline games. Run from game/."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
from tempfile import TemporaryFile
from time import perf_counter

args = argparse.ArgumentParser(description=__doc__)
args.add_argument("--node", default="node")
args.add_argument("--bun", default="bun")
args.add_argument("--rounds", type=int, default=4)
args.add_argument("--scale", type=int, default=1, help="multiply the number of seed samples")
args.add_argument("--prefix", default="runtime-v1")
args.add_argument("--only", choices=("verify", "selfplay", "league", "collect", "policy"))
args.add_argument("--jobs", type=int, default=1, help="parallel shards for league and collect")
opt = args.parse_args()
if min(opt.rounds, opt.scale, opt.jobs) < 1:
    args.error("Expected positive rounds, scale and jobs")

if not Path(__file__).resolve().parents[1].joinpath('selfplay.ts').is_file():
    args.error("The TypeScript runtime comparison was retired. Use fc21b43f7 for reproduction or rust/ai/paired/run.py for native policies.")

runtimes = {"Node": [opt.node, "--experimental-strip-types"], "Bun": [opt.bun, "--no-env-file"]}
for name, (path, _) in runtimes.items():
    print(name, subprocess.check_output([path, "--version"], text=True).strip())
print(f"prefix={opt.prefix} scale={opt.scale} rounds={opt.rounds} jobs={opt.jobs}")
env = os.environ.copy()
for key in ("SPARRING", "CHALLENGE", "WIDE", "AI_DIGEST", "AI_TRACE", "CORP", "RUNNER",
            "SHARD", "SHARDS", "SPLIT", "TRACE", "PERTURB", "LEVEL", "MODES"):
    env.pop(key, None)
env.update(AI_STATS="json", NODE_NO_WARNINGS="1")


def run(runtime, command, settings):
    argv = runtimes[runtime] + command
    # Capture stdout without a pipe buffer. wait4 returns peak RSS for this child only.
    with TemporaryFile() as out:
        start = perf_counter()
        pid = os.posix_spawnp(argv[0], argv, {**env, **settings},
                              file_actions=[(os.POSIX_SPAWN_DUP2, out.fileno(), 1)])
        _, status, usage = os.wait4(pid, 0)
        elapsed = perf_counter() - start
        if status:
            raise SystemExit(f"{argv} exited with status {os.waitstatus_to_exitcode(status)}")
        out.seek(0)
        lines = out.read().decode().splitlines()
    rss = usage.ru_maxrss / (1024**2 if sys.platform == "darwin" else 1024)
    metrics = {"wall_s": elapsed, "peak_MiB": rss}
    if command[0] == "selfplay.ts":
        stats = json.loads(lines.pop())
        games = stats["games"]
        metrics.update(decisions_per_s=stats["decisionsPerSecond"], choose_us=1000 * stats["meanAiMs"])
        lines.append(f"{games} games, {stats['steps']} decisions, longest {stats['longest']}")
    elif command[0] == "policyEval.ts":
        results = [json.loads(line) for line in lines]
        games = sum(row["samples"] for row in results)
        metrics["choose_us"] = 1000 * sum(row.pop("ms") for row in results) / sum(row["steps"] for row in results)
        lines = [json.dumps(row) for row in results]
    else:
        games = len(lines)
        if not games:
            raise SystemExit("No league games")
    metrics["games_per_s"] = games / elapsed
    return lines, metrics, games


def batch(runtime, command, settings):
    if command[0] != "league.ts" or opt.jobs == 1:
        return run(runtime, command, settings)
    if opt.jobs > int(command[3]):
        args.error("More shards than samples per pair. Increase --scale.")

    def shard(i):
        return run(runtime, command, {**settings, "SHARD": str(i), "SHARDS": str(opt.jobs)})

    start = perf_counter()
    with ThreadPoolExecutor(max_workers=opt.jobs) as pool:
        trials = list(pool.map(shard, range(opt.jobs)))
    elapsed = perf_counter() - start
    output = [line for lines, _, _ in trials for line in lines]
    report = {"wall_s": elapsed, "games_per_s": len(output) / elapsed,
              "largest_shard_MiB": max(m["peak_MiB"] for _, m, _ in trials)}
    return output, report, len(output)


def compare(title, command, settings, verify=False):
    print(title, flush=True)
    reference = None
    times = {"Node": [], "Bun": []}
    for i in range(1 if verify else opt.rounds):
        for name in (runtimes if i % 2 == 0 else reversed(runtimes)):
            lines, report, games = batch(name, command, settings)
            if reference is None:
                reference = lines
            elif lines != reference:
                for a, b in zip(reference, lines):
                    if a != b:
                        raise SystemExit(f"{name} differs from first Node run\n{a[:200]}\n{b[:200]}")
                raise SystemExit(f"{name} output length differs")
            times[name].append(report)
            if not verify:
                print(i + 1, name, games, {k: round(v, 3) for k, v in report.items()}, flush=True)
    if verify:
        print("Matched", reference[-1], flush=True)
        return
    for name, trials in times.items():
        print("Median", name, {k: round(median(t[k] for t in trials), 3) for k in trials[0]})


def selfplay(n):
    return ["selfplay.ts", str(n * opt.scale), opt.prefix]


# Validate semantic choices, automatic timing routes and final boards separately.
if opt.only in (None, "verify"):
    compare("All difficulties, sparring", selfplay(1), {"SPARRING": "all", "AI_DIGEST": "1"}, True)
    compare("Architect, constructed", selfplay(1), {"WIDE": "1", "CHALLENGE": "1", "AI_DIGEST": "1"}, True)
if opt.only in (None, "selfplay"):
    compare("Architect, sparring", selfplay(24), {"SPARRING": "hard"})
if opt.only in (None, "league"):
    compare("Architect, league", ["league.ts", "evaluate", opt.prefix, str(2 * opt.scale), "new,new"], {})
if opt.only in (None, "collect"):
    compare("Training examples", ["league.ts", "collect", opt.prefix, str(3 * opt.scale), "mix,mix"], {})
if opt.only in (None, "policy"):
    compare("Paired policy evaluation", ["policyEval.ts", str(2 * opt.scale), opt.prefix],
            {"SPARRING": "1", "OUTCOMES": "1", "BASELINE": "bench/previous.ts"})
