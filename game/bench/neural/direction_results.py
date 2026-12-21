"""E1127. Compare exploration on unseen deal seeds, clustered by registration.

Run direction_results.py DIRECTORY A_SHA B_SHA from operator game/.
These self-play measurements do not estimate post-training playing strength.
"""
import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
import direction_trial as trial
from dual_report import require

METRICS = ('align', 'variance', 'main', 'kinds', 'titles', 'voluntary', 'steps', 'win')


def read(root, job, pin):
    raw = regular(root/(job+'.json')).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed experiment')
    data = json.loads(raw)
    spec, indices = trial.schedule(job)
    expected = sha256(json.dumps(spec, separators=(',', ':')).encode()).hexdigest()
    require(data['job'] == job and data['actor'] == trial.source.WINDOWS
            and data['policy'] == trial.source.WEIGHTS[job] and data['deals'] == expected
            and data['axes'] == sha256(trial.directions().numpy().tobytes()).hexdigest()
            and data['indices'] == indices and data['window'] == trial.WINDOW
            and data['strength'] == trial.ETA and set(data['arms']) == set(trial.ARMS),
            'Wrong exploration plan')
    rows = {}
    for arm, record in data['arms'].items():
        rows[arm] = record['rows']
        require(len(rows[arm]) == trial.GAMES and all(isfinite(record[k]) and record[k] > 0
                for k in ('play_s', 'audit_s')), 'Missing games or timing')
        for i, d in enumerate(rows[arm]):
            require(d['deal'] == i and d['winner'] in ('corp', 'runner')
                    and re.fullmatch('[0-9a-f]{64}', d['digest'])
                    and 0 < d['voluntary'] <= d['steps']-d['passes'] <= d['steps'] <= 24000
                    and 0 <= d['kinds'] <= d['main'] <= min(d['voluntary'], trial.WINDOW)
                    and 0 <= d['titles'] <= d['voluntary'] and isfinite(d['align'])
                    and 0 <= d['variance'] <= d['main']+1e-6
                    and 0 <= d['tv'] <= trial.ETA*d['voluntary']
                    and -1e-5 <= d['kl'] <= trial.ETA*d['voluntary']
                    and d['first'][0] == trial.codes(job, i).randrange(2*trial.AXES),
                    'Inconsistent game receipt')
            if arm == 'clean':
                require(d['kl'] == d['tv'] == 0, 'Changed clean distribution')
    require(all(x['first'] == y['first'] for x, y in zip(rows['redraw'], rows['persistent'], strict=True)),
            'Changed first draw')
    matchups = [[trial.key(deck) for deck in pair] for pair in spec['pairs']]
    return data, matchups


def array(record):
    return np.array([[float(row['winner'] == 'runner') if k == 'win' else row[k]
                      for k in METRICS] for row in record['rows']], dtype=np.float64)


def paired(delta, draws):
    # Unit = complete pair of registrations, never a decision. Both chance
    # streams share that pair. Condition on the two policies and random bank.
    require(delta.ndim == 3 and delta.shape[0] == 2 and delta.shape[1] == draws.shape[1],
            'Missing paired trajectories')
    avg = delta.mean(0)
    sampled = avg[draws].mean(1)
    intervals = np.quantile(sampled, [.025, .975], axis=0)
    return {name: dict(mean=avg[:, j].mean().item(), by_job=delta[:, :, j].mean(1).tolist(),
                       by_format=avg[:, j].reshape(2, -1).mean(1).tolist(),
                       paired95=intervals[:, j].tolist()) for j, name in enumerate(METRICS)}


def screen(arms, effects):
    coherent = all(effects[arm]['align']['paired95'][0] > 0
                   and min(effects[arm]['align']['by_job']) > 0 for arm in ('redraw', 'clean'))
    breadth = all(arms['persistent'][k] >= .9*max(arms['clean'][k], arms['redraw'][k])
                  for k in ('titles', 'kinds'))
    modest = all(.002 <= arms[k]['kl_per_choice'] <= .03 for k in ('redraw', 'persistent'))
    return dict(coherent=coherent, breadth=breadth, modest=modest, replicate=coherent and breadth and modest)


def report(root, pins):
    spec = list(trial.source.SCHEDULE)
    first, second = [read(root, name, pin) for name, pin in zip(spec, pins, strict=True)]
    require(first[1] == second[1] and first[0]['torch'] == second[0]['torch'], 'Unmatched lists or runtime')
    runs = [first[0]['arms'], second[0]['arms']]
    totals, arrays = {}, {}
    for arm in trial.ARMS:
        records = [r[arm] for r in runs]
        fields = arrays[arm] = np.stack([array(record) for record in records])
        means = dict(zip(METRICS, fields.mean((0, 1)).tolist(), strict=True))
        rows = [row for r in records for row in r['rows']]
        n = sum(r['voluntary'] for r in rows)
        totals[arm] = dict(means, games=len(rows), wins=sum(r['winner'] == 'runner' for r in rows),
                           steps_total=sum(r['steps'] for r in rows), choices_total=n,
                           kl_per_choice=sum(r['kl'] for r in rows)/n, tv_per_choice=sum(r['tv'] for r in rows)/n,
                           play_s=sum(r['play_s'] for r in records), audit_s=sum(r['audit_s'] for r in records))
    # Preserve the fixed Standard/Open composition in every resample.
    rng = np.random.default_rng(1127)
    half = trial.GAMES//2
    draws = np.concatenate([rng.integers(i, i+half, size=(12000, half)) for i in (0, half)], 1)
    effects = {k: paired(arrays['persistent']-arrays[k], draws) for k in ('redraw', 'clean')}
    return dict(inputs=pins, summary=totals, persistent_minus=effects, screen=screen(totals, effects))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('root', type=Path)
    cli.add_argument('pins', nargs=2)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
