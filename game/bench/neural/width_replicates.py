"""Paired E157 fresh Scratch width trials. Run from game/ with the local reader.

  python -B bench/neural/width_replicates.py .neural/cloud-width-e157 --preflight
  python -B bench/neural/width_replicates.py .neural/cloud-width-e157/attempt-... --controller LOG [--partial]

All output is JSON. Only complete pairs contribute contrasts. Terminal
archives provide checkpoints as opaque bytes and logs, never executable input.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_replicates import plan, terminal_receipts
from dual_report import require
from fork_curve import read
from scale import arguments, assignments, schedule
from width_measure import compare, trial


QUEUE = 'cloud-width-e157'
LAUNCH = '50eb07a333a8521836067f31b53a34daff7d43e7cef1ea018546a1aafa32f4a8'
PLAN = '14a06caeb3dc1ebbd61c9d4563755e724242e373063053f14e9325828fd38dac'
REFERENCE = '1cafec5f943f433d6c4a35e613bca7f97868f9083e94f3ef54825b90a2fc1b67'
SOURCE = 'e83d540b0a5b1f03cef483fc4fe9d1cc2b1c28a41562aae8270c0db6d96d55fc'
SEEDS = {'width-a': 173, 'width-b': 179}
END = 32768
BLOCK = 2048
IMIT = '.neural/study/imit-v2.pt'
RIVAL = '.neural/long-d/imitation-049152.pt'


def design():
    jobs, lanes = [], []
    for seed, order in zip(SEEDS, ((192, 256), (256, 192)), strict=True):
        lane = []
        for width in order:
            name = f'{seed}-scratch-w{width}'
            output = '.neural/' + name
            args = ['.neural/width-source/bench/neural/scale.py', output,
                    '--scratch-width', str(width), '--total', str(END), '--block', str(BLOCK),
                    '--lane', 'scratch', '--imitation', IMIT, '--rival', RIVAL,
                    '--deals', seed, '--runtime', 'bun', '--control-cache', f'.neural/{seed}-controls',
                    '--eval-games', '144', '--games', '1024', '--workers', '16', '--parallel', '1024',
                    '--binary', '--registration-prefix', '--headless', '--persistent', '--bucket',
                    '--bf16', '--deterministic', '--cuda-graphs', '--ordinary-beliefs',
                    '--temperature', '.6', '--resident', '--training-seed', str(SEEDS[seed]),
                    '--eval-every', str(END)]
            jobs.append(dict(name=name, args=args, outputs=[output]))
            lane.append(name)
        lanes.append(lane)
    return jobs, lanes


def recipe(pins, seed, width):
    require(width in (192, 256) and seed in SEEDS and pins[IMIT] != pins[RIVAL],
            'Unknown arm or unreserved rival')
    fixed = dict(source=SOURCE, imitation=pins[IMIT], rival=pins[RIVAL],
                 config=dict(width=width, depth=3, mechanics=True), lane='scratch',
                 games=1024, workers=16, parallel=1024, evaluation=144, eval_every=END,
                 groups=1, batch=1024, temperature=.6, runtime=dict(sha256=pins['bun'], version='1.4.4'),
                 training=seed, training_seed=SEEDS[seed], binary=True, bf16=True, bucket=True,
                 cuda_graphs=True, headless=True, persistent=True, progress=0., fade=8192,
                 ordinary_beliefs=True, deterministic=True, resident=True, registration_prefix=True,
                 width_start=dict(recipe='neutral-v1', seed=SEEDS[seed]))
    steps = list(schedule(END, BLOCK, lane='scratch', eval_every=END))
    require(len(steps) == 16 and [s['end'] for s in steps if s['evaluate']] == [END]
            and all(s['past'] == max(0, s['start'] - BLOCK) for s in steps), 'Unexpected width schedule')
    return dict(fixed=fixed, steps=steps)


def recipes(root):
    require(root.name == QUEUE, 'Wrong width queue')
    pins = plan(root, pin=PLAN)
    jobs, lanes = design()
    require(read(root / 'jobs.json')['jobs'] == jobs and read(root / 'lanes.json') == lanes,
            'Unexpected width jobs or device order')
    result = {}
    for job in jobs:
        args = arguments(job['args'][1:])
        result[job['name']] = recipe(pins, args.deals, args.scratch_width)
    return result


def preflight(root):
    matched = {}
    configs = recipes(root)
    for config in configs.values():
        f = config['fixed']
        hashes = [h for step in config['steps'] for h in assignments(f, step)]
        require(len(hashes) == 32 and matched.setdefault(f['training'], hashes) == hashes,
                'Unmatched training draws')
    require(len({h for sequence in matched.values() for h in sequence}) == 64, 'Repeated training draws')
    return dict(queue=QUEUE, launch=LAUNCH, source=SOURCE, reference=REFERENCE, lanes=design()[1],
                rival=next(iter(configs.values()))['fixed']['rival'], assignments=matched)


def receipts(controller, attempt, partial):
    _, lanes = design()
    slots = {job: i for i, lane in enumerate(lanes) for job in lane}
    hashes = terminal_receipts(controller, attempt, QUEUE, LAUNCH, slots, training_marks=(END // BLOCK,))
    require(hashes, 'No completed width games for this attempt')
    for lane in lanes:
        done = [name for name in lane if name in hashes]
        require(done == lane[:len(done)], 'Missing earlier width completion')
    pending = [name for name in slots if name not in hashes]
    require(partial or not pending, 'Missing terminal receipts for ' + ', '.join(pending))
    return hashes, pending


def report(attempt, controller, partial=False, *, load=False):
    configs = recipes(attempt.parent)
    hashes, pending = receipts(controller, attempt, partial)
    completed, first, pairs, measured = {}, {}, [], {}
    for name, config in configs.items():
        if name not in hashes:
            continue
        result = trial(attempt, name, hashes[name], config, REFERENCE,
                       phases=measured.setdefault(name, []) if load else None)
        seed, width = result[0]['seed'], result[0]['width']
        completed[seed, width] = result
        first.setdefault(seed, result[0]['training'])
    if len(first) == 2:
        a, b = first.values()
        require(a['rollout_hashes'][0] != b['rollout_hashes'][0]
                and set(a['assignments']).isdisjoint(b['assignments']), 'Seed overlap')
    for seed in SEEDS:
        if (seed, 192) in completed and (seed, 256) in completed:
            pairs.append(compare(completed[seed, 192], completed[seed, 256]))
    data = dict(queue=QUEUE, launch=LAUNCH, attempt=attempt.name, archives=hashes,
                pending=pending, complete=not pending, trials=[r for r, _ in completed.values()], pairs=pairs)
    if load:
        from training_phases import simultaneous
        slots = {job: i for i, lane in enumerate(design()[1]) for job in lane}
        data['load'] = simultaneous(attempt / 'load.jsonl', slots, data['trials'], measured)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('path', type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--controller', type=Path)
    mode.add_argument('--preflight', action='store_true')
    parser.add_argument('--partial', action='store_true')
    parser.add_argument('--load', action='store_true', help='classify simultaneous rollout and PPO polls')
    args = parser.parse_args()
    if args.load and args.preflight:
        parser.error('Monitor samples need terminal archives and a controller log')
    if args.partial and args.preflight:
        parser.error('Partial reports need a controller log')
    result = preflight(args.path) if args.preflight else report(args.path, args.controller, args.partial, load=args.load)
    print(json.dumps(result, allow_nan=False))


if __name__ == '__main__':
    main()
