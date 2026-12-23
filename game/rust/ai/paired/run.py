r"""Compare each native seat against the same fixed opponent and engine.

From game/rust, give a trusted, API-compatible baseline ai/ source directory.
The comparison uses the current card pool, decks, rules and priors in both arms.

    old=$(mktemp -d)
    git archive "$BASELINE" ai | tar -x -C "$old"
    python3 -B ai/paired/run.py "$old/ai" --seed challenge --jobs 2
    python3 -B ai/paired/run.py "$old/ai" --seed attrition --runner adv-anarch \
        --runner snowmelt --rounds 5 --jobs 2
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT.parent / "data"
SOURCES = "sparringCorp sparringRunner advancedSparring challengers archetypes worlds".split()
VARIANTS = {"old": [False, False], "corp": [True, False], "runner": [False, True]}


def build(baseline, tmp, jobs):
    # Neither checkout needs to declare a dependency on the other. Keep the
    # generated manifest, prior policy and updated scratch lockfile outside both.
    project = tmp / "rust" / "paired"
    project.mkdir(parents=True)
    (tmp / "data").symlink_to(DATA, target_is_directory=True)
    shutil.copytree(baseline / "src", project / "src")
    shutil.copyfile(baseline / "build.rs", project / "build.rs")
    shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
    shutil.copyfile(Path(__file__).with_name("main.rs"), project / "main.rs")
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
[dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
trace7-rules = {{ path = {json.dumps(str(ROOT / 'rules'))} }}
trace7-ai = {{ path = {json.dumps(str(ROOT / 'ai'))} }}
sha2 = "0.10"
[build-dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = {{ version = "1", features = ["float_roundtrip"] }}
[profile.release]
incremental = true
debug = "line-tables-only"
[profile.release.package."*"]
debug = false
""")
    target = ROOT / "target"
    subprocess.run(["cargo", "build", "--offline", "--release", "--bin", "paired",
                    "--jobs", str(jobs), "--target-dir", target], cwd=project, check=True)
    return shutil.copy2(target / "release" / "paired", tmp)


def schedule(args):
    decks = {}
    for source in SOURCES:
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
                               limit=4200, manual=args.manual)


def run(binary, deals, jobs):
    # Preserve output order independently of the worker count.
    def batch(chunk):
        rows = [json.dumps(dict(deal, candidate=variant))
                for deal in chunk for variant in VARIANTS.values()]
        data = subprocess.check_output([binary], input="\n".join(rows) + "\n", text=True)
        reports = [json.loads(line) for line in data.splitlines()]
        if len(reports) != len(rows):
            raise ValueError("Incomplete game reports")
        for i, deal in enumerate(chunk):
            start = i * len(VARIANTS)
            yield dict(seed=deal["seed"], **dict(zip(VARIANTS, reports[start:start + len(VARIANTS)])))

    # Materialize each result inside the worker, including the subprocess call.
    chunks = [deals[i:i + 8] for i in range(0, len(deals), 8)]
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for group in pool.map(lambda chunk: list(batch(chunk)), chunks):
            yield from group


def report(games):
    failed = False
    for mode in VARIANTS:
        rows = [game[mode] for game in games]
        counts = {key: sum(row[key] for row in rows)
                  for key in ["ice", "upgrades", "assets", "sabotage", "hq", "rd"]}
        for seat in ["corp", "runner", "draw"]:
            counts[seat] = sum(row["winner"] == seat for row in rows)
        counts["faults"] = sum(row["error"] is not None for row in rows)
        counts["caps"] = sum(not row["error"] and not row["winner"] for row in rows)
        failed |= bool(counts["faults"] or counts["caps"])
        if mode != "old":
            pairs = [(g["old"], g[mode]) for g in games if g["old"]["winner"] and g[mode]["winner"]]
            counts["gained"] = sum(a["winner"] != mode == b["winner"] for a, b in pairs)
            counts["lost"] = sum(a["winner"] == mode != b["winner"] for a, b in pairs)
            counts["changed_trace"] = sum(a["trace"] != b["trace"] for a, b in pairs)
        print(json.dumps(dict(mode=mode, games=len(rows), **counts)))
        for game in games:
            if not game[mode]["winner"]:
                print(game["seed"], mode, game[mode]["error"] or "cap")
    return int(failed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("--seed", default="paired")
    parser.add_argument("--corp", action="append")
    parser.add_argument("--runner", action="append")
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--level", type=int, choices=[0, 1, 2], default=2)
    parser.add_argument("--manual", action="store_true")
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--output", type=Path, help="Write per-deal JSON lines to a new file")
    args = parser.parse_args()
    deals = list(schedule(args))
    if args.jobs < 1 or not deals:
        parser.error("Choose positive jobs and rounds and compatible deck formats")
    with TemporaryDirectory() as tmp:
        binary = build(args.baseline, Path(tmp), args.jobs)
        games = list(run(binary, deals, args.jobs))
    if args.output:
        with args.output.open("x") as out:
            for game in games:
                print(json.dumps(game), file=out)
    raise SystemExit(report(games))
