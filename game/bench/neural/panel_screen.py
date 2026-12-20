"""E749. Audit selection across five Scratch forks sharing one control.

From game/ run panel_screen.py e686 or, after all three paired receipts,
panel_screen.py e726. Reads only completed development outcomes. One
family pair carries all opponents, methods, grids and seats together.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import matched_panels
from scorecard import FINAL, SIDES
from stream_fixture import require


ROOT = Path('.neural')
FIELDS = ('corp_hard', 'corp_transfer', 'runner_hard', 'runner_transfer')
DRAWS = 32768


def read(path):
    return json.loads(path.read_bytes())


def panels(study, arm):
    """Bind each raw result to its previously verified checkpoint receipt."""
    def graph(path):
        return ROOT/path/'graph'/'panels'/(arm+'-graph')

    if study == 'e686':
        root = ROOT/'continued-e686'
        control = read(root/'ordinary.json')[arm]
        sources = dict(ordinary=(graph(root.name), control['after']),
                       parent=(root/'parents'/(arm+'-graph'), control['before']))
        for name, folder, report in [
                ('two_step', 'credit-e687', 'continued-e686/two_step'),
                ('positive', 'clone-e711/positive', 'clone-e711/positive'),
                ('uniform', 'clone-e711/uniform', 'clone-e711/uniform'),
                ('merge', 'pool-e718/merge', 'pool-e718/merge'),
                ('half', 'pool-e718/half', 'pool-e718/half')]:
            check = read(ROOT/(report+'.json'))
            require(check['candidate'] == name and check['baseline'] == 'ordinary'
                    and check[arm]['before'] == control['after'], 'Wrong ordinary comparator')
            sources[name] = graph(folder), check[arm]['after']
    else:
        require(study == 'e726', 'Unknown study')
        root = ROOT/'runner-e726'
        base = read(root/'paired.json')
        control = base['checkpoints']['control'][arm]
        sources = dict(ordinary=(graph(root.name+'/control'), control),
                       parent=(root/'panels'/(arm+'-parent'), base['fields'][arm]['checkpoint']))
        for folder, names in [('runner-e726', ('runner',)), ('offer-e734', ('offer', 'common')),
                              ('history-e737', ('own', 'joint'))]:
            check = read(ROOT/folder/'paired.json')
            require(check['fields'] == base['fields'] and check['checkpoints']['control'][arm] == control,
                    'Changed starting field or control')
            for name in names:
                sources[name] = graph(folder+'/'+name), check['checkpoints'][name][arm]
    require(len({sha for _, sha in sources.values()}) == len(sources) == 7, 'Expected unique endpoints')
    return sources


def grid(study, arm):
    sources = panels(study, arm)
    reference, pin = sources.pop('ordinary')
    records = {}
    for name, (folder, sha) in sources.items():
        key, test, ref, new, old = matched_panels(folder, reference)
        require(key == 'checkpoint' and test['checkpoint'] == sha and ref['checkpoint'] == pin
                and ref['deals'] == ('stretch-e657-' if study == 'e686' else 'runner-e726-')+arm+'-dev'
                and len(new) == 144 and records.setdefault('ordinary', old) == old, 'Changed panel')
        records[name] = new
    require(not any(d.capped for deals in records.values() for d in deals), 'Capped games')
    keys = [d.families for d in records['ordinary']]
    require(len(set(keys)) == len(keys) and [len(set(x)) for x in zip(*keys)] == [12, 12],
            'Expected each family pair once')

    def outcomes(deal):
        return [[deal.winners[('net', r) if seat == 'corp' else (r, 'net')] == seat
                 for r in FINAL] for seat in SIDES]

    return sorted(keys), {name: np.array([outcomes(d) for _, d in sorted(zip(keys, deals))], dtype=int)
                          for name, deals in records.items()}


def choose(wins, source):
    """Choose on total transfer only, keeping ordinary eligible and disclosing ties."""
    rivals = [k for k in wins if k != 'parent']
    totals = {k: int(wins[k][source, :, :, 1:].sum()) for k in rivals}
    winners = [k for k in rivals if totals[k] == max(totals.values())]
    results = {}
    for method in winners:
        diff = wins[method]-wins['ordinary']
        results[method] = dict(selection=int(diff[source, :, :, 1:].sum()),
                               other_transfer=diff[1-source, :, :, 1:].sum(axis=(0, 2)).tolist(),
                               other_hard=diff[1-source, :, :, 0].sum(axis=0).tolist())
    return results


def simultaneous(deltas, *, draws=DRAWS):
    """Centered multiplier bootstrap conditional on these trained policies.

    Each element of deltas is a vector of paired gains by family pair.
    Reuse one random sign per pair across every contrast. This preserves
    covariance with the shared comparator and between seats.
    """
    x = np.stack(list(deltas.values()), axis=1)
    n, m = x.shape
    require(n > 1 and m and np.isfinite(x).all(), 'Bad contrast matrix')
    estimate = x.mean(axis=0)
    centered = x-estimate
    scale = np.linalg.norm(centered, axis=0)
    standardized = centered/np.where(scale > 0, scale, 1.)
    rng = np.random.default_rng(749)
    peaks = []
    for i in range(0, draws, 1024):
        signs = 2.*rng.integers(2, size=(min(1024, draws-i), n))-1
        peaks.append(np.max(np.abs(signs @ standardized), axis=1))
    critical = float(np.quantile(np.concatenate(peaks), .95, method='higher'))
    radius = critical*scale/np.sqrt(n*(n-1))
    return dict(critical=critical, draws=draws, pairs=n,
                contrasts={name: dict(delta=float(v), band=[float(v-h), float(v+h)])
                           for name, v, h in zip(deltas, estimate, radius, strict=True)})


def report(study):
    pairs, a = grid(study, 'a')
    other, b = grid(study, 'b')
    require(pairs == other and a.keys() == b.keys(), 'Unmatched development fields')
    wins = {k: np.stack([a[k], b[k]]) for k in a}
    contrasts, splits = {}, {}
    for name in wins:
        if name in ('parent', 'ordinary'):
            continue
        for base in ('ordinary', 'parent'):
            diff = wins[name]-wins[base]
            # Grid, family pair, seat, rival. Keep Hard separate from transfer.
            cells = np.stack([diff[..., 0], diff[..., 1:].mean(axis=-1)], axis=-1)
            for field, by_grid in zip(FIELDS, cells.reshape(2, len(pairs), 4).transpose(2, 0, 1), strict=True):
                key = '/'.join([name, base, field])
                contrasts[key] = by_grid.mean(axis=0)
                splits[key] = by_grid.mean(axis=1).tolist()
    return dict(study=study, select_a=choose(wins, 0), select_b=choose(wins, 1),
                splits=splits, **simultaneous(contrasts))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('study', choices=('e686', 'e726'))
    print(json.dumps(report(parser.parse_args().study), allow_nan=False))
