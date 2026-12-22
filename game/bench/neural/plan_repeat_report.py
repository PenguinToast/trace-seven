"""E1264, E1266 and E1267. Check repeated play, forecasts, order and allocation.

From the CPU operator game/ with one BLAS thread, use -IB
plan_repeat_report.py .neural SHA0_1 SHA0_2 ... SHA3_1 SHA3_2.
Supply proof hashes in learner-major order, excluding the pilot.
"""
from argparse import ArgumentParser
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import opening_pairs as base
import opening_pairs_score as original
import plan_actions as visible
import plan_repeat as repeat
import plan_repeat_score as score
import plan_order
import plan_budget


def evidence(path, slot, draw, pin):
    proof = json.loads(visible.checked(path/'proof.json', pin))
    files = proof['files']
    require(draw in (1, 2) and proof == dict(
        label=repeat.LABEL, slot=slot, draw=draw, n=visible.N, source=visible.PINS[slot],
        code=base.pin(Path(repeat.__file__)), collector=original.COLLECTOR,
        replay=base.pin(Path(visible.__file__)), files=files)
        and base.pin(Path(base.__file__)) == original.COLLECTOR
        and set(files) == set(repeat.OUTPUTS)
        and {p.name for p in path.iterdir()} == set(files) | {'proof.json'}, 'Wrong repeated sample')
    for name, digest in files.items():
        visible.checked(path/name, digest)
    return files


def continuation(folder, slot, draw, pin, tapes, first):
    path = repeat.directory(folder, slot, draw)
    files = evidence(path, slot, draw, pin)
    work, seed, old, prior = tapes
    require(regular(work).read_bytes() == regular(path/'work.json').read_bytes(), 'Different work')
    roots, arms = repeat.audited(path, visible.N, old, prior)
    # Check the new activations for alignment only. Even tiny differences
    # from a different inference batch cannot change the E1262 forecasts.
    features = np.load(BytesIO(visible.checked(path/'features.npy', files['features.npy'])),
                       allow_pickle=False)
    width = sum(len(r['scores']) for r in roots if r)
    require(features.shape == (width, 192) and np.isfinite(features).all()
            and all(np.isfinite(r['scores']).all() for r in roots if r), 'Bad repeated activations')
    with np.load(BytesIO(visible.checked(path/'observed.npz', files['observed.npz'])),
                 allow_pickle=False) as values:
        data = {k: values[k] for k in values}
    visible.validate(data, roots)
    require(all(np.array_equal(first[k], data[k]) for k in ('active', 'state', 'actions', 'kinds', 'before')),
            'Changed opening inputs')
    replay = visible.replay(path/'work.json', seed, roots, arms, slot)
    require(all(np.array_equal(data[k], replay[k]) for k in data), 'Continuation replay mismatch')
    wins = np.array([[int(a['ends'][i]['winner'] == 'runner') for a in arms] for i in range(visible.N)])
    return data['counts'], wins, plan_order.encode(data['events'], slot, draw), plan_budget.targets(roots, wins)


def report(folder, pins):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and os.environ.get('TRACE7_WIRE_LISTS','0') != '1'
            and len(set(pins)) == len(pins) == 8, 'Require eight distinct CPU captures')
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    rows, kinds, counts, wins, orders, values = [], [], [], [], [], []
    for slot in range(4):
        tapes = visible.tapes(folder, slot, False)
        cohort = original.sample(folder, slot, visible.PINS[slot])
        first = visible.read(folder, slot, score.PINS[slot])
        require(np.array_equal(first['active'], [r[3] for r in cohort])
                and not first['before'].any(), 'Changed original intervention')
        rows.extend(cohort)
        kinds.append(first['kinds'])
        outcomes0 = np.asarray([r[2] for r in cohort])
        labels0 = plan_budget.targets(tapes[2], outcomes0)
        require(np.array_equal(labels0, [r[7] for r in cohort]), 'Wrong original future labels')
        arms = [(first['counts'], outcomes0, plan_order.encode(first['events'], slot, 0), labels0)]
        for draw in (1, 2):
            arms.append(continuation(folder, slot, draw, pins[2*slot+draw-1], tapes, first))
        labels, outcomes, sequences, horizons = zip(*arms, strict=True)
        values.append(np.stack(horizons))
        orders.append(np.stack(sequences))
        counts.append(np.stack(labels))
        wins.append(np.stack(outcomes))
    index, slot, _, active, _, _, features, _ = map(np.asarray, zip(*rows, strict=True))
    result = score.summarize(index, slot, active, np.concatenate(kinds), features,
                             np.concatenate(counts, axis=1), np.concatenate(wins, axis=1))
    order = plan_order.summarize(index, slot, active, np.concatenate(kinds), features,
                                 np.concatenate(orders, axis=1))
    budget = plan_budget.summarize(index, slot, active, features, np.concatenate(values, axis=1),
                                   np.concatenate(wins, axis=1))
    return dict(pins=list(pins), **result, order=order, budget=budget)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=8)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
