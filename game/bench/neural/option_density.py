"""E1313. Estimate the effect of retaining a plan using both observed trajectory laws.

Reconstruct the E1307 histories with option_density.py ARM on CPU in
operator game/. Then use option_density.py report. Do not fit on outcomes.
The original paired win differences remain the primary evidence.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import option_field as field
from option_pairs import compare
from option_field_results import read


PINS = {
    'hold': '5efc0e5ffade95ed3776cca8606208193280e51f88310fa2e6725fe0e9260311',
    'redraw': '43d61c373cc2849c0ed70dd319e595652e4142ee38d38797dd796319052a9c37',
    'fixed': '0d9c5bb455d7df99cc7cb7708bc43e9a36acdb2060f8bc44166b115d93b21766',
}


def load(root, arm, parent, spec, deals):
    return read(root, PINS[arm], arm, parent, spec, deals)[0]


def collect(arm):
    from option_likelihood import likelihoods
    root = field.cpu()
    path = root/f'option-density-e1313-{arm}.json'
    require(not path.exists(), 'Use the existing readback')
    spec, pairs, deals = field.schedule(root)
    parent = list(field.pilot.observers(root, field.SLOT))[-1][1]
    models = field.heads(root, parent, spec, pairs)
    net = list(field.pilot.policies(root, field.SLOT))[-1]
    load(root, arm, parent, spec, deals)
    directory = field.directory(root, arm)
    report = json.loads(field.pilot.checked(directory/'report.json', PINS[arm]))
    values = []
    for start in range(0, field.DEALS, field.N):
        work = directory/f'work-{start}.json'
        tape = directory/f'accepted-{start}.json'
        require(json.loads(field.pilot.checked(work, report['files'][work.name])) ==
                field.field(spec, deals, start), 'Different deals')
        actor, evidence = field.rollout(work, net, models[arm], arm)
        require(json.loads(field.pilot.checked(tape, report['files'][tape.name])) == evidence,
                'The original action or plan history changed')
        rows, _ = actor.credited(evidence['ends'])
        field.pilot.verify(actor.head, rows)
        scores = likelihoods(actor, models)
        require(len(scores) == len(evidence['ends']), 'Missing scores')
        values.extend(scores)
        print(arm, start, evidence['steps'], flush=True)
    field.pilot.checked(field.pilot.source.EXE, field.pilot.ACTOR)
    field.pilot.save(path, dict(source=PINS[arm], arm=arm, scores=values))
    print(sha256(path.read_bytes()).hexdigest(), flush=True)


def evaluation(wins, log_odds, block):
    """Balanced mixture with known normalization. A pair contributes a SUM."""
    require(wins.shape == log_odds.shape and wins.ndim == 2 and wins.shape[0] == 2
            and wins.shape[1] >= block >= 1 and np.isin(wins, [0, 1]).all()
            and np.isfinite(log_odds).all(), 'Invalid paired sample')
    z = np.tanh(.5*log_odds)
    raw = wins[0]-wins[1]
    pair = (z*(wins-.5)).sum(0)
    residual = z.sum(0)
    # Also consider the entire concurrently acted block as one joint
    # trajectory. This permits floating-point dependence on other games
    # through the batch shape. Only seven blocks make this check noisy.
    start = np.arange(0, wins.shape[1], block)
    joint_z = np.tanh(.5*np.add.reduceat(log_odds, start, axis=1))
    joint = (joint_z*np.add.reduceat(wins-.5, start, axis=1)).sum(0)

    def intervals(x):
        rng = np.random.default_rng(1313)
        draws = rng.integers(0, len(x), (8000, len(x)))
        return np.quantile(100*x[draws].mean(1), [.025, .975]).tolist()

    size = np.diff(np.r_[start, len(raw)])
    omit = 100*(joint.sum()-joint)/(len(raw)-size) if len(start)>1 else None
    return dict(games=len(raw), pp=float(100*pair.mean()), paired95=intervals(pair),
                raw_pp=float(100*raw.mean()), minus_raw95=intervals(pair-raw),
                center0_pp=float(100*(pair+.5*residual).mean()), center1_pp=float(100*(pair-.5*residual).mean()),
                excess=float(residual.mean()), excess95_pp=intervals(residual),
                moment_error=float((z[0]-z[1]-np.square(z).sum(0)).mean()),
                rms=float(np.sqrt(np.square(z).mean())), maximum=float(abs(z).max()),
                joint_pp=float(100*joint.sum()/len(raw)),
                joint_omit_pp=[float(omit.min()), float(omit.max())] if omit is not None else None)


def report(pins):
    root = field.cpu()
    spec, pairs, deals = field.schedule(root)
    parent = list(field.pilot.observers(root, field.SLOT))[-1][1]
    field.heads(root, parent, spec, pairs)
    games, scores = {}, {}
    require(pins.keys() == PINS.keys() and len(set(pins.values())) == 3, 'Missing or repeated law')
    for arm, pin in pins.items():
        games[arm] = load(root, arm, parent, spec, deals)
        data = json.loads(field.pilot.checked(root/f'option-density-e1313-{arm}.json', pin))
        require(data['source'] == PINS[arm] and data['arm'] == arm
                and len(data['scores']) == field.DEALS, 'Different source')
        scores[arm] = data['scores']
        for g, row in zip(games[arm], scores[arm], strict=True):
            require(row.keys() == PINS.keys() and all(np.isfinite(x) and x <= 1e-9 for x in row.values()),
                    'Invalid action law')
            opening = None
            cross = False
            for _, _, turn, _, _, first in g['mains']:
                if first:
                    opening = turn
                cross |= turn != opening
            require(cross or abs(row['hold']-row['redraw']) < 1e-9, 'Effect before a second turn')
    results = {}
    for other in ('redraw', 'fixed'):
        arms = ('hold', other)
        check = compare(*(games[a] for a in arms), redraw=other == 'redraw')
        require(not check['anomalous'], 'Unattributed numerical divergence')
        wins = np.array([[g['winner'] == 'runner' for g in games[a]] for a in arms], dtype=float)
        odds = np.array([[v['hold']-v[other] for v in scores[a]] for a in arms])
        result = evaluation(wins, odds, field.N)
        require(abs(result['raw_pp']-check['pp']) < 1e-10, 'Paired estimate changed')
        results[other] = result
    return results


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('arm', choices=(*PINS, 'report'))
    cli.add_argument('--pins', type=json.loads)
    args = cli.parse_args()
    if args.arm == 'report':
        print(json.dumps(report(args.pins), allow_nan=False, sort_keys=True))
    else:
        collect(args.arm)
