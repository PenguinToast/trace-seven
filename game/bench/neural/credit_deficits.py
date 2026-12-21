"""E1018. Do transfer deficits recur on fresh deals, and does self-play close them?

Run credit_deficits.py --previous or --mid SHA256 [--end SHA256] in
the operator game directory with the pinned CPU scoring environment.
No games, learning, policy selection or confirmation access. The only
partition is fixed using the preceding course's terminal transfer panel.
Add --rate-gains to a terminal E991 run for paired whole-cell intervals.
"""
import argparse
from dataclasses import replace
from tempfile import TemporaryDirectory
from unittest.mock import patch
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from identity_transfer import won
from pooled_growth import panels, LANES, MID, ROUNDS, SIDES, TRANSFER, FINAL, growth, read


RELAY = '690df80d79d400018e6db4aa4810347ec0d6383f9115547e43d494b725c2738d'
STRIDE = 'd28ceb9ed68bcc42550eabc9c903c1433fb8519f80393fc781ce01b78eed0f0c'
CREDIT = '1b65550ac9fb6b34a440666d6720e2b743a5caf7a757ad8a0a9538b81c003355'


def saved(field, age, pin):
    raw = regular(field.root/f'through-{age}.json').read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed development panel')
    return json.loads(raw)


def archived(field, pin, age=ROUNDS):
    """Verify a closed course even after E992 retired its duplicate weights."""
    report, = field.plan.TARGET.glob('attempt-*/'+field.receipt)
    with TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        paths, _ = panels.weights(report.parent.absolute(), ROUNDS, replace(field, root=Path(tmp)))
        grid = panels.grid

        def local(job, points, ref, evaluate, source):
            require(not evaluate and source is field and all(paths[k][1] == v[1] for k,v in points.items()),
                    'Changed historical scores or weights')
            return grid(job, {k: paths[k] for k in points}, ref, False, source)

        with patch.object(panels, 'grid', local):
            return read(field, age, pin)


def histories(mid=None, end=None):
    """Return both grids and lanes in the same family order, with exact weight continuity."""
    require(mid or not end, 'Expected midpoint receipt')
    old = panels.study(stride=True) if mid else panels.study(relay=True)
    new = panels.study(credit=True) if mid else panels.study(stride=True)
    old_report, earlier = archived(old, STRIDE if mid else RELAY)
    age, pin = (ROUNDS, end) if mid and end else (MID, None) if mid else (ROUNDS, STRIDE)
    if pin or any(new.plan.TARGET.glob('attempt-*/'+new.receipt)):
        report, current = archived(new, pin, age)
    else:
        report, current = read(new, age, pin)
    stages = [0, MID] if age == MID else [0, MID, ROUNDS]
    require(report['reference'] == old_report['reference'] == new.reference()
            and report['linux_reference'] == old_report['linux_reference'] == new.plan.REFERENCE
            and old.plan.PAST_SHA == new.plan.PAST_SHA and FINAL == ('hard', *TRANSFER), 'Changed scoring engine')
    if mid:
        for i, h in ((0, CREDIT), (MID, mid)):
            prev = saved(new, i, h)
            require(prev['controls'] == report['controls'] and prev['reference'] == report['reference']
                    and all(report['growth'][k] == v for k, v in prev['growth'].items())
                    and all(report['panels'][j][k]['sha'] == v['sha']
                            for j, entries in prev['panels'].items() for k, v in entries.items()),
                    'Changed midpoint or control cache')
        require(json.loads(json.dumps(growth(current, stages, report['mean_gpu_hours_per_learner'],
                                             rule=new.rule))) == report['growth'], 'Unverified midpoint')
    require(len({h for r in (old_report, report) for g in r['controls'].values()
                 for h in g.values()}) == 16, 'Reused deals between courses')
    ids, seen, arrays = {}, set(), {s: [] for s in SIDES}
    for source, target in zip(old.rule.SEEDS, new.rule.SEEDS, strict=True):
        for i, lane in enumerate(LANES):
            p = earlier[source][lane, ROUNDS]
            later = [current[target][lane, t] for t in stages]
            require(p['sha'] == later[0]['sha'] and old.rule.rate(source, i) == new.rule.rate(target, i),
                    'Different parent or rate')
            for stage in later:
                require(stage['sha'] not in seen, 'Repeated learner')
                seen.add(stage['sha'])
            games = []
            for stage in [p, *later]:
                lookup = {g.families: g for g in stage['games']}
                require(len(lookup) == len(stage['games']) == 144 and
                        all(len({k[j] for k in lookup}) == 12 for j in (0, 1)), 'Missing cells')
                for key, g in lookup.items():
                    identity = g.identities, g.lists, g.labels
                    require(not g.capped and ids.setdefault(key, identity) == identity,
                            'Capped game or changed registered matchup')
                games.append([lookup[k] for k in sorted(lookup)])
            for seat in SIDES:
                arrays[seat].append([[[[won(g, seat, r, actor) for r in FINAL]
                                      for actor in ('net', 'hard')] for g in group] for group in games])
    require(len(ids) == 144 and len(seen) == 4*len(stages), 'Different family sets')
    return {s: np.asarray(v, dtype=np.int32) for s,v in arrays.items()}, sorted(ids), report


def scores(data):
    # Learner x panel x cell x actor x opponent. The two siblings use
    # identical controls. Never count a cached game twice as evidence.
    require(data.ndim == 5 and data.shape[0] == 4 and data.shape[1] in (3, 4)
            and data.shape[3:] == (2, 4) and np.isin(data, [0, 1]).all(), 'Invalid score table')
    net, control = data[:, :, :, 0], data[:, :, :, 1]
    require(np.array_equal(control[::2], control[1::2]) and (control[:, 1:] == control[:, 1:2]).all(),
            'Unmatched control')
    prior = (net[:, 0, :, 1:] - control[:, 0, :, 1:]).sum(axis=(0, 2))
    return prior < 0, net[:, 1:], control[::2, 1]


def contrasts(mask, current, control, select, draw):
    # Uncertainty conditional on all four fitted networks. Resample
    # whole registration cells within the fixed historical strata.
    results, reps = {}, {}
    for name, indices in [('behind', mask), ('rest', ~mask)]:
        panel = current[:, :, indices, :][..., select]
        cached = control[:, indices, :][..., select]
        count = int(indices.sum())
        require(count > 1, 'Insufficient comparison cells')
        wins = panel.sum(axis=(0, 2, 3))
        by_grid = np.split(panel[:, -1] - panel[:, 0], 2)
        gaps = panel.mean(axis=(0, 3)) - cached.mean(axis=(0, 2))
        change = gaps[-1]-gaps[0]
        values = np.stack((gaps[0], gaps[-1], change))*100
        samples = values[:, draw[name]].mean(2)
        reps[name] = samples
        results[name] = dict(cells=count, games=int(panel[:, 0].size), wins=wins.tolist(),
                             control=[int(cached.sum()), int(cached.size)],
                             change_by_grid=[round(float(v.mean()*100), 4) for v in by_grid],
                             start_gap_pp=float(values[0].mean()), end_gap_pp=float(values[1].mean()),
                             change_pp=float(values[2].mean()),
                             change95=np.quantile(samples[2], [.025, .975]).tolist())
    diff = reps['behind']-reps['rest']
    for i, field in enumerate(('start_gap_pp','end_gap_pp','change_pp')):
        results[field] = [results['behind'][field]-results['rest'][field],
                          *np.quantile(diff[i], [.025, .975]).tolist()]
    return results


def rate_gains(data, proof):
    """Keep both seats, all seeds, rates and rivals tied to one draw of registration cells."""
    rng = np.random.default_rng(1037)
    draw = rng.integers(144, size=(8000, 144))

    def estimate(cells):
        require(cells.shape == (144,), 'Incomplete paired estimate')
        bounds = np.quantile(cells[draw].mean(1), [.025, .975])
        return [float(100*x) for x in (cells.mean(), *bounds)]

    out = {}
    for seat in SIDES:
        _, net, control = scores(data[seat])
        require(net.shape == (4, 3, 144, 4), 'Require complete E991 panels')
        summary = out[seat] = {}
        for name, indices in [('transfer', [1, 2, 3]), *[(k, [i]) for i,k in enumerate(FINAL)]]:
            panel = net[..., indices]
            old, new = (panel[:, t].mean((0, 2)) for t in (0, -1))
            rival = control[..., indices].mean((0, 2))
            row = summary[name] = dict(change_pp=estimate(new-old), gap_pp=estimate(new-rival))
            gains = []
            for rate, positions in [('base', [0, 3]), ('fast', [1, 2])]:
                subset = panel[positions]
                expected = proof['growth']['240'][seat][name][rate]
                wins = subset.sum((0, 2, 3)).tolist()
                require(wins[0] == expected['start'] and wins[-1] == expected['end']
                        and all(v['rate'] == (3e-6 if rate == 'base' else 6e-6)
                                for v in expected['per_learner']), 'Wrong E991 rate group')
                gains.append((subset[:, -1]-subset[:, 0]).mean((0, 2)))
                row[rate] = dict(wins=wins, change_pp=estimate(gains[-1]))
            row['interaction_pp'] = estimate(gains[1]-gains[0])
    return out


def report(mid=None, end=None, *, rates=False):
    require(not rates or end, 'Rates require E991 endpoint')
    data, keys, proof = histories(mid, end)
    rng = np.random.default_rng(1018)
    results = {}
    for seat in SIDES:
        mask, net, control = scores(data[seat])
        draw = {k: rng.integers(n, size=(8000, n)) for k, n in
                [('behind', int(mask.sum())), ('rest', int((~mask).sum()))]}
        seat_rows = results[seat] = {}
        for name, selected in [('transfer', list(range(1, 4))), *[(k, [i]) for i,k in enumerate(FINAL)]]:
            entry = contrasts(mask, net, control, selected, draw)
            panel = net[..., selected]
            baseline = control[..., selected]
            entry.update(total_games=int(panel[:, 0].size),
                         wins=panel.sum(axis=(0, 2, 3)).tolist(),
                         hard_control=[int(baseline.sum()), int(baseline.size)])
            seat_rows[name] = entry
        delta = net[:, -1, :, 1:] - net[:, 0, :, 1:]
        for i, label in enumerate(('corp','runner')):
            families = sorted({k[i] for k in keys})
            seat_rows[label+'_family'] = {f:int(delta[:, [k[i]==f for k in keys]].sum()) for f in families}
    report = dict(mid=mid, end=end, hours=proof['mean_gpu_hours_per_learner'], result=results)
    if rates:
        report['rates'] = rate_gains(data, proof)
    return report


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--previous', action='store_true')
    mode.add_argument('--mid')
    cli.add_argument('--end')
    cli.add_argument('--rate-gains', action='store_true')
    args = cli.parse_args()
    print(json.dumps(report(args.mid, args.end, rates=args.rate_gains), allow_nan=False))
