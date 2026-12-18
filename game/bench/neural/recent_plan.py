"""Prepare the inert E253 pair from local E222 bytes. Run from game/ with -B.

Use --check for read-only verification. No worker imports or execution.
"""
import argparse
import json
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from dual_report import require
from index_replicates import fingerprint
from scale import arguments
from segment_plan import members, read_plan, windows_json
import structure_replicates as structure


SOURCE = Path('.neural/cloud-recent-e222')
TARGET = Path('.neural') / structure.LONG_RECENT
PREVIOUS = structure.STUDIES[SOURCE.name]
LONG = structure.STUDIES[TARGET.name]


def jobs(base):
    """Retain the registered learner and opponent schedule, apart from fresh random streams."""
    pair, lanes = [], []
    for old, (seed, number) in zip(PREVIOUS.seeds, LONG.seeds.items(), strict=True):
        lane = []
        for suffix in LONG.jobs:
            order = base['jobs'][len(pair)]
            require(order['name'] == f'{old}-{suffix}', 'Unexpected original job or order')
            name = f'{seed}-{suffix}'
            args = [arg.replace(old, seed) for arg in order['args']]
            outputs = [arg.replace(old, seed) for arg in order['outputs']]
            if suffix.startswith('scratch-'):
                args[args.index('--total') + 1] = str(LONG.panels[-1])
                args[args.index('--training-seed') + 1] = str(number)
                args.extend(['--eval-every', str(LONG.panels[1] - LONG.panels[0])])
            pair.append(dict(name=name, args=args, outputs=outputs))
            lane.append(name)
        lanes.append(lane)
    return pair, lanes


def verify_jobs(pair, lanes):
    require([j['name'] for j in pair] == [k for lane in lanes for k in lane], 'Unexpected plan order')
    for lane, (seed, number) in zip(lanes, LONG.seeds.items(), strict=True):
        require(lane == [seed + '-' + s for s in LONG.jobs], 'Unexpected lane assignment')
        baseline = Path('.neural') / lane[0]
        for i, name in enumerate(lane):
            job = next(j for j in pair if j['name'] == name)
            argv = job['args']
            if i == 2:
                require(not job['outputs'] and argv == ['.neural/recent-source/bench/neural/fork_curve.py',
                        baseline.as_posix(), '.neural/' + lane[1], '--lane', 'scratch', '--json'],
                        'Wrong comparison or direction')
                continue
            args = arguments(argv[1:])
            require(argv[0] == '.neural/recent-source/bench/neural/scale.py'
                    and args.directory == Path('.neural') / name and job['outputs'] == [args.directory.as_posix()]
                    and args.at == structure.START and args.total == LONG.panels[-1] and args.block == structure.BLOCK
                    and args.eval_every == 4096 and args.eval_games == 144 and args.games == 1024
                    and args.lane == 'scratch' and args.training_seed == number and args.deals == seed
                    and args.control_cache == Path('.neural') / (seed + '-controls')
                    and args.from_run == Path('.neural/long-f') and args.rival.as_posix() == structure.RIVAL
                    and args.initial_panels == (baseline if i else None)
                    and args.fork_relation == ('recent' if i else None), 'Unexpected matched training protocol')


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd() / SOURCE
            and TARGET.resolve() == Path.cwd() / TARGET, 'Run from game/ with local queue directories')
    base, lanes, files = read_plan(SOURCE)
    require(fingerprint([base, lanes, files]) == PREVIOUS.manifest
            and dual_queue.plan(SOURCE)[1] == PREVIOUS.launch, 'Expected the original E222 package')
    pair, groups = jobs(base)
    verify_jobs(pair, groups)
    target = dict(base, jobs=pair)
    require(fingerprint([target, groups, files]) == LONG.manifest, 'Changed E253 plan')
    if not check:
        # Reuse E222 without repacking any checkpoint, Bun binary or learner.
        TARGET.mkdir()
        for name in ('inputs.tar.gz', 'files.json'):
            with (SOURCE/name).open('rb') as src, (TARGET/name).open('xb') as dst:
                shutil.copyfileobj(src, dst)
        for name, payload in [('lanes.json', groups), ('jobs.json', target)]:
            with (TARGET/name).open('xb') as dst:
                dst.write(windows_json(payload))
    require(read_plan(TARGET) == [target, groups, files], 'Wrong E253 jobs, lanes or files')
    members(TARGET, target, files)
    require(dual_queue.plan(TARGET)[1] == LONG.launch, 'Changed E253 launcher')
    preflight = structure.preflight(TARGET)
    return dict(plan=LONG.manifest, inputs=target['inputs'], files=len(files), panels=LONG.panels,
                bytes=(TARGET/'inputs.tar.gz').stat().st_size, **preflight)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
