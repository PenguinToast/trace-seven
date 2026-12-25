r"""Compare each native seat against the same fixed opponent and engine.

From game/rust, give a trusted, API-compatible baseline ai/ source directory.
The comparison uses the current card pool, decks, rules and priors in both arms.

    python3 -B ai/paired/run.py path/to/ai --seed challenge --jobs 2 \
        --output path/to/results/deals.jsonl

See AI.md for extracting a disposable baseline and keeping the summary.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext
import json
import os
from pathlib import Path
import shutil
import math
import statistics
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT.parent / "data"
SOURCES = "sparringCorp sparringRunner advancedSparring challengers archetypes worlds".split()
EXTENDED = ["eternalSparring", "rebootPreconstructed", "originalDecks"]
VARIANTS = {"old": [False, False], "corp": [True, False], "runner": [False, True]}


def build(baseline, tmp, jobs, typescript=False):
    # Neither checkout needs to declare a dependency on the other. Keep the
    # generated manifest, prior policy and updated scratch lockfile outside both.
    project = tmp / "rust" / "paired"
    project.mkdir(parents=True)
    (tmp / "data").symlink_to(DATA, target_is_directory=True)
    shutil.copytree(baseline / "src", project / "src")
    shutil.copyfile(baseline / "build.rs", project / "build.rs")
    shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
    for driver in Path(__file__).parent.glob("*.rs"):
        shutil.copyfile(driver, project / driver.name)
    features = []
    if typescript:
        (project / "native").mkdir()
        (project / "native" / "matches").symlink_to(ROOT / "server" / "src" / "native" / "matches",
                                                      target_is_directory=True)
        features = ["--features", "typescript"]
    (project / "Cargo.toml").write_text(f"""
[package]
name = "trace7-comparison"
version = "0.1.0"
edition = "2024"
publish = false
[lib]
name = "baseline"
[[bin]]
name = "paired"
path = "main.rs"
[features]
default = ["order-audit"]
order-audit = []
replay-audit = []
typescript = ["dep:trace7-live"]
[dependencies]
trace7-live = {{ path = {json.dumps(str(ROOT / 'live'))}, optional = true, features = ["manual"] }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
trace7-rules = {{ path = {json.dumps(str(ROOT / 'rules'))} }}
trace7-ai = {{ path = {json.dumps(str(ROOT / 'ai'))} }}
sha2 = "0.10"
[build-dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = {{ version = "1", features = ["float_roundtrip"] }}
[profile.release]
debug = "line-tables-only"
[profile.release.package."*"]
debug = false
""")
    # The generated crate has a different source path on every invocation.
    # Cargo's lock cannot protect a later copy of a shared release/paired.
    # Retain only the private executable while the games run.
    with TemporaryDirectory(prefix="target-", dir=tmp.resolve()) as target:
        env = dict(os.environ, CARGO_TARGET_DIR=target, CARGO_BUILD_BUILD_DIR=target, CARGO_INCREMENTAL="0")
        subprocess.run(["cargo", "build", "--offline", "--release", "--bin", "paired", *features,
                        "--jobs", str(jobs)], cwd=project, env=env, check=True)
        binary = "paired.exe" if os.name == "nt" else "paired"
        return shutil.move(str(Path(target) / "release" / binary), str(tmp))


def schedule(args):
    decks = {}
    sources = SOURCES + (EXTENDED if getattr(args, "extended", False) else [])
    for source in sources:
        decks.update(json.loads((DATA / f"{source}.json").read_text()))

    def names(side, picks):
        available = sorted(k for k, deck in decks.items() if deck["side"] == side)
        if picks and not set(picks).issubset(available):
            raise ValueError(f"Unknown {side} deck. Choose among {available}")
        return sorted(set(picks)) if picks else available

    for n in range(args.rounds):
        for corp in names("corp", args.corp):
            for runner in names("runner", args.runner):
                if decks[corp]["format"] == decks[runner]["format"]:
                    yield dict(seed=f"{args.seed}/{n}/{corp}/{runner}",
                               decks=[decks[corp], decks[runner]], level=args.level,
                               limit=4200, manual=args.manual, audit=args.audit)


def variants(typescript):
    modes = {name: dict(candidate=value) for name, value in VARIANTS.items()}
    if typescript:
        for i, seat in enumerate(("corp", "runner")):
            modes["ts_" + seat] = dict(candidate=VARIANTS["old"], typescript=i)
    return modes


def run(binary, deals, jobs, typescript=False):
    modes = variants(typescript)
    command = [binary, Path(__file__).with_name("reference.mjs")] if typescript else [binary]
    # Preserve output order independently of the worker count.
    def batch(chunk):
        rows = [json.dumps(dict(deal, **settings))
                for deal in chunk for settings in modes.values()]
        data = subprocess.check_output(command, input="\n".join(rows) + "\n", text=True)
        reports = [json.loads(line) for line in data.splitlines()]
        if len(reports) != len(rows):
            raise ValueError("Incomplete game reports")
        for i, deal in enumerate(chunk):
            start = i * len(modes)
            yield dict(seed=deal["seed"], **dict(zip(modes, reports[start:start + len(modes)])))

    # Materialize each result inside the worker, including the subprocess call.
    chunks = [deals[i:i + 8] for i in range(0, len(deals), 8)]
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for group in pool.map(lambda chunk: list(batch(chunk)), chunks):
            yield from group


def audit_summary(games, mode):
    totals = Counter()
    empty, income, tools = Counter(), Counter(), Counter()
    yes, no = Counter(), Counter()
    stops = dict(retries=0, streaks=0, longest_streak=0)
    repeats = dict(same_turn=0, later_turn=0, streaks=0, longest_streak=0)
    optional = {}
    roots = {}
    menus = {}
    opaque = {}
    collisions = {}
    for game in games:
        row = game[mode]
        if "audit" not in row:
            continue
        board = row["audit"]
        if audit := board.get("menus"):
            totals["menu_probes"] += audit["probes"]
            totals["menu_changes"] += audit["changed"]
            totals["probe_errors"] += audit["errors"]
            for field, table in [("effects", menus), ("opaque", opaque), ("collisions", collisions)]:
                for key, hit in audit.get(field, {}).items():
                    count = table.setdefault(key, dict(count=0, seed=game["seed"], step=hit["first"]))
                    count["count"] += hit["count"]
        ops = board["operations"]
        totals["operations"] += sum(ops["played"].values())
        totals["unresolved"] += ops["unresolved"]
        totals["flat_operations"] += sum(hit["flat"] for hit in ops["hits"])
        empty.update(ops["empty_plays"])
        rewards = board["rewards"]
        totals["income_comparisons"] += rewards["comparisons"]
        income.update(hit["alternative"] for hit in rewards["better_income"])
        for key, hit in rewards.get("roots", {}).items():
            count = roots.setdefault(key, dict(offered=0, chosen=0, rezzed=0))
            for field in ("offered", "chosen", "rezzed"):
                count[field] += hit[field]
            if hit["first_offer"] is not None:
                count.setdefault("first_offer", dict(seed=game["seed"], step=hit["first_offer"]))
        for hit in rewards["remote_returns"]:
            repeats["same_turn" if hit["same_turn"] else "later_turn"] += 1
            # A maximal streak of consecutive basic runs ending in leave
            # crosses three exactly once, even when it lasts several turns.
            length = hit["consecutive"]
            repeats["streaks"] += length == 3
            if length >= 3:
                repeats["longest_streak"] = max(repeats["longest_streak"], length)
        if lethal := rewards.get("lethal_on_run"):
            totals["lethal_on_run"] += 1
            totals["lethal_from_rezzed_ice"] += bool(lethal["rezzed_ice"])
        for hit in rewards["repeated_stops"]:
            stops["retries"] += 1
            stops["streaks"] += hit["count"] == 3
            stops["longest_streak"] = max(stops["longest_streak"], hit["count"])
        for key, hit in rewards["optional"].items():
            count = optional.setdefault(key, dict(declined=0, chosen=0))
            for field in ("declined", "chosen"):
                count[field] += hit[field]
            for field in ("first_decline", "first_choice"):
                if hit[field] is not None:
                    count.setdefault(field, dict(seed=game["seed"], step=hit[field]))
        for key, (declined, accepted) in rewards["unclassified"].items():
            no[key] += declined
            yes[key] += accepted
        stalls = board["stalls"]
        totals["probes"] += stalls["probes"]
        totals["probe_errors"] += bool(stalls["error"])
        if stalls["witness"]:
            tools[stalls["witness"]["tool"]] += 1
    return dict(**totals, empty_targets=empty, better_income=income, routes=tools,
                remote_returns=repeats, repeated_stops=stops, optional=optional,
                order_sensitive_effects=menus, identical_offers=opaque, comparison_collisions=collisions,
                roots=roots, never_rezzed={key: hit for key, hit in roots.items()
                                           if hit["offered"] >= 4 and not hit["rezzed"]},
                always_declined={key: count for key, count in no.most_common()
                                 if count >= 4 and not yes[key]})


def compare_typescript(games, minimum):
    # Inference is by deal. The two seats share lists and a shuffle.
    def win(result, seat):
        return 0.5 if result["winner"] == "draw" else int(result["winner"] == seat)

    def estimate(values):
        mean = statistics.mean(values)
        error = 1.96 * statistics.stdev(values) / math.sqrt(len(values)) if len(values) > 1 else None
        return dict(delta_pp=mean, half_width_95_pp=error)

    for name in ("old", "candidate"):
        differences = {}
        for seat in ("corp", "runner"):
            mode = "old" if name == "old" else seat
            differences[seat] = [
                100 * (win(row[mode], seat) - win(row["ts_" + seat], seat))
                for row in games
            ]
        differences["both"] = [(c + r) / 2 for c, r in zip(differences["corp"], differences["runner"])]
        print(json.dumps(dict(mode=name + "_minus_typescript",
                              **{k: estimate(v) for k, v in differences.items()})))

    if minimum:
        for i, seat in enumerate(("corp", "runner")):
            played, reference = Counter(), Counter()
            for row in games:
                played.update(row[seat]["prints"][i])
                reference.update(row["ts_" + seat]["prints"][i])
            omitted = {key: n for key, n in reference.most_common() if n >= minimum and not played[key]}
            print(json.dumps(dict(mode="unused_prints", seat=seat, typescript_counts=omitted)))


def report(games, typescript=False, minimum=None, deck_format=None):
    failed = False
    for mode in variants(typescript):
        rows = [game[mode] for game in games]
        counts = {key: sum(row[key] for row in rows)
                  for key in ["ice", "upgrades", "assets", "sabotage", "hq", "rd"]}
        for seat in ["corp", "runner", "draw"]:
            counts[seat] = sum(row["winner"] == seat for row in rows)
        counts["faults"] = sum(row["error"] is not None for row in rows)
        counts["caps"] = sum(not row["error"] and not row["winner"] for row in rows)
        if deck_format is not None:
            counts["format"] = deck_format
        failed |= bool(counts["faults"] or counts["caps"])
        if mode != "old":
            seat = mode.split("_")[-1]
            pairs = [(g["old"], g[mode]) for g in games if g["old"]["winner"] and g[mode]["winner"]]
            counts["gained"] = sum(a["winner"] != seat == b["winner"] for a, b in pairs)
            counts["lost"] = sum(a["winner"] == seat != b["winner"] for a, b in pairs)
            counts["changed_trace"] = sum(a["trace"] != b["trace"] for a, b in pairs)
        if any("audit" in row for row in rows):
            counts["audit"] = audit_summary(games, mode)
            failed |= bool(counts["audit"]["probe_errors"])
        print(json.dumps(dict(mode=mode, games=len(rows), **counts)))
        for game in games:
            if not game[mode]["winner"]:
                print(game["seed"], mode, game[mode]["error"] or "cap")
            if "audit" in game[mode] and game[mode]["audit"]["stalls"]["error"]:
                print(game["seed"], mode, game[mode]["audit"]["stalls"]["error"])
    if typescript and not failed:
        compare_typescript(games, minimum)
    return int(failed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("--seed", default="paired")
    parser.add_argument("--corp", action="append")
    parser.add_argument("--runner", action="append")
    parser.add_argument("--extended", action="store_true",
                        help="Include Eternal, Reboot and original decks, reporting each format separately")
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--level", type=int, choices=[0, 1, 2], default=2)
    parser.add_argument("--manual", action="store_true")
    parser.add_argument("--audit", action="store_true",
                        help="Review order-sensitive choices, empty targets, declined rewards, income, remote returns, repeated stops and deferred runs")
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--output", type=Path, help="Write per-deal JSON lines to a new file")
    parser.add_argument("--typescript", action="store_true",
                        help="Add archived TypeScript Hard in both seats against the baseline (requires Node)")
    parser.add_argument("--print-coverage", type=int, metavar="MIN",
                        help="Count plays and installs. Flag unused cards with at least MIN TypeScript uses")
    args = parser.parse_args()
    scratch = os.environ.get("TRACE7_SCRATCH") or None
    if scratch and args.output and Path(scratch).resolve() in args.output.resolve().parents:
        parser.error("Use a new --output file outside disposable scratch, e.g. in TRACE7_RESULTS")
    if args.print_coverage is not None and (not args.typescript or args.print_coverage < 1):
        parser.error("Print coverage requires --typescript and a positive minimum count")
    if args.typescript and (args.level != 2 or args.audit):
        parser.error("The TypeScript comparison requires Hard and excludes native-only audit probes")
    if args.typescript and args.extended:
        parser.error("Extended formats require two native policies")
    deals = list(schedule(args))
    if args.print_coverage:
        for deal in deals:
            deal["print_coverage"] = True
    if args.jobs < 1 or not deals:
        parser.error("Choose positive jobs and rounds and compatible deck formats")
    games = []
    groups = {}
    with TemporaryDirectory(prefix="trace7-paired-", dir=scratch) as tmp:
        binary = build(args.baseline, Path(tmp), args.jobs, args.typescript)
        # Keep completed reports even if a later batch fails or is cancelled.
        with args.output.open("x") if args.output else nullcontext() as out:
            for i, game in enumerate(run(binary, deals, args.jobs, args.typescript)):
                if args.extended:
                    game["format"] = deals[i]["decks"][0]["format"]
                    groups.setdefault(game["format"], []).append(game)
                if out is not None:
                    print(json.dumps(game), file=out, flush=True)
                games.append(game)
    if groups:
        raise SystemExit(max(report(rows, deck_format=name) for name, rows in sorted(groups.items())))
    raise SystemExit(report(games, args.typescript, args.print_coverage))
