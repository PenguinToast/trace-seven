"""E864. Compare frozen E849 forecasts on the same registrations, different chance.

Run from game/ with CUDA hidden, one BLAS thread and Bun on PATH:
python -IB bench/neural/matchup_openings.py E851_ATTEMPT
Add --transfer to use the next 40 rounds for E865. Use --save PATH to
retain the predictions privately. Supply --read PATH --sha256 HASH on a
later invocation to evaluate that snapshot without loading any weights.
The parent values estimate outcomes under the continuing learners. They
are not the original rollout values. No held-out positions or training.
"""
import argparse
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_promotion
import circuit_parents
import circuit_registration
import circuit_results as circuit
from circuit_rule import LANES, WORKLOADS, digest, require
import opening_values
import published_window
from segment_plan import members, read_plan

SOURCE = '.neural/bounded-ab-source'
SCRIPT = '9e78d594830a2de7743ecb572c44fa5324e147818faeea5d6cf1a607e0c5f396'
ROUNDS = 40
ORDINARY = 430


def stage(folder):
    """Use the same rules, catalogue, model and four parents as this course."""
    plan = circuit.plan
    job, _, files = read_plan(plan.TARGET)
    keep = {path for _, _, path in plan.paths()} | {k for k in files if k.startswith(SOURCE+'/')}
    members(plan.TARGET, job, files, overlay=folder, replace=set(files)-keep)
    path = folder/SOURCE/'bench/neural'
    script = (HERE/'opening_values.ts').read_bytes().replace(b'\r\n', b'\n')
    require(digest(script) == SCRIPT, 'Changed opening extractor')
    with (path/'opening_values.ts').open('xb') as dest:
        dest.write(script)
    return path


def lane_data(net, path, files, window, name, slot, paired, seeds, offset):
    lane = LANES[slot]
    work = files.pop(lane+'-workload.json')
    require(digest(work) == WORKLOADS[f'{name}-{slot}'], 'Wrong training grid')
    schedule = json.loads(work)['rounds'][offset:offset+ROUNDS]
    del work
    wins, forecasts, markers = [], [], []
    for i, expected in enumerate(schedule, offset):
        stem = f'{lane}/{i:04d}'
        marker = window['markers'][stem]
        data, choices, checked, _ = actor_promotion.inputs(
            name, stem, marker, files, expected, gates=circuit.worker.CROSSOVER)
        spec = json.loads(data)
        pairs = spec['pairs'][:ORDINARY]
        key = digest(circuit_parents.canonical(pairs))
        require(paired[i-offset] == key and spec['seed'] not in seeds
                and all(deck['format'] == ('standard' if j < 161 else 'open')
                        for j, pair in enumerate(pairs) for deck in pair), 'Unexpected pairing or chance')
        seeds.add(spec['seed'])
        first = [moves[0] for moves in choices[:ORDINARY]]
        require(all(type(v) is int and v in (0, 1) for v in first), 'Invalid opening decision')
        # Only the Corp opening action advances the game to the Runner view.
        raw = subprocess.check_output(['bun', path/'opening_values.ts'],
                                      input=json.dumps(dict(spec=spec, corp=first)).encode())
        rows = list(opening_values.packed_rows(raw, ORDINARY))
        forecasts.append((opening_values.values(net, rows)+1)/2)
        wins.append([row['winner'] == 'corp' for row in checked[:ORDINARY]])
        markers.append(marker)
        if (i+1) % 10 == 0:
            print(name, lane, i+1, file=sys.stderr, flush=True)
    return np.array(wins, dtype=np.uint8), np.stack(forecasts), digest(circuit_parents.canonical(markers))


def registrations(offset):
    grid = json.loads(circuit_registration.table(offset, ROUNDS))
    return [[[grid['decks'][j] for j in pair] for pair in row[:ORDINARY]]
            for row in grid['registrations']]


def gather(attempt, folder, paired, offset):
    jobs, course, scripts = circuit._inputs(attempt)
    path = stage(folder)
    sys.path.insert(0, str(path))
    import model
    require(Path(model.__file__).resolve() == path/'model.py', 'Expected packaged E851 network')
    wins, forecasts, sources = [], [], []
    seeds = set()
    for job in jobs:
        name = job['name']
        files, window, _ = published_window.read(attempt, job)
        circuit._review(files, window, job, course, scripts)
        require(window['count'] >= 2*(offset+ROUNDS), 'Incomplete E851 prefix')
        for slot, lane in enumerate(LANES):
            target, = [p for j, k, p in circuit.plan.paths() if (j, k) == (name, lane)]
            payload = (folder/target).read_bytes()
            parent = circuit_parents.admit(course.parents[name][lane], name, lane, payload)
            state = torch.load(BytesIO(payload), weights_only=True, map_location='cpu')
            require(state['metadata']['teacher_free'] is True
                    and state['schema']['profile'] == circuit_parents.PROFILE, 'Unexpected starting model')
            net, _ = model.load(BytesIO(payload), state['schema'], torch.device('cpu'))
            w, f, pin = lane_data(net.eval(), path, files, window, name, slot, paired, seeds, offset)
            sources.append(dict(job=name, lane=lane, parent=parent['checkpoint'], markers=pin))
            wins.append(w)
            forecasts.append(f)
        del files
    require(len(seeds) == ROUNDS*4 and len(paired) == ROUNDS
            and [v['job'] for v in sources] == ['circuit-a']*2+['circuit-b']*2, 'Wrong course layout')
    return np.stack(wins, axis=2), np.stack(forecasts, axis=2), sources


def evaluate(args):
    offset = ROUNDS if args.transfer else 0
    pairs = registrations(offset)
    keys = [digest(circuit_parents.canonical(row)) for row in pairs]
    tag = dict(launch=circuit.plan.LAUNCH, offset=offset, script=SCRIPT,
               registrations=digest(circuit_parents.canonical(keys)))
    if args.read:
        require(not args.attempt and not args.save, 'Read an existing snapshot or generate new forecasts')
        raw = args.read.read_bytes()
        require(digest(raw) == args.sha256, 'Changed forecasts')
        with np.load(BytesIO(raw), allow_pickle=False) as saved:
            require(json.loads(saved['tag'].item()) == tag, 'Wrong forecast rotation')
            wins, forecasts = saved['wins'], saved['forecasts']
            sources = json.loads(saved['sources'].item())
    else:
        require(not args.sha256 and args.attempt and args.attempt.resolve(strict=True).parent
                == circuit.plan.TARGET.resolve(strict=True), 'Expected E851 attempt')
        if args.save:
            require(not args.save.exists() and Path('.neural').resolve() in args.save.resolve().parents,
                    'Expected a fresh private output')
        with TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
            wins, forecasts, sources = gather(args.attempt.resolve(), Path(tmp), keys, offset)
        if args.save:
            with args.save.open('xb') as dest:
                np.savez(dest, tag=json.dumps(tag), wins=wins, forecasts=forecasts, sources=json.dumps(sources))
            print('Forecast SHA-256', digest(args.save.read_bytes()), file=sys.stderr, flush=True)
    if args.transfer:
        from matchup_transfer import summarize
        report = summarize(wins, forecasts, pairs, own=args.own)
    else:
        from matchup_error import summarize
        report = summarize(wins, forecasts)
    return dict(**tag, sources=sources, games=wins.size, own=args.own, report=report)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    cli.add_argument('--transfer', action='store_true')
    cli.add_argument('--own', action='store_true', help='Secondary same-origin check on saved E865 data')
    cli.add_argument('--save', type=Path)
    cli.add_argument('--read', type=Path)
    cli.add_argument('--sha256')
    args = cli.parse_args()
    require(not args.own or (args.read and args.transfer), 'Use --own with --read and --transfer')
    require(os.getenv('CUDA_VISIBLE_DEVICES') in ('', '-1'), 'Hide CUDA for this CPU analysis')
    torch.set_num_threads(1)
    print(json.dumps(evaluate(args), allow_nan=False))
