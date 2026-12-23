"""E1529. Are later choices comparable in the forecast and actual game?

Run reply_menu_score.py in the CPU study environment. Follow the proposed
second turn only when its first substitution has positive mean support
among simulated worlds offering the same ordered pair of public options.
"""
from collections import Counter
from itertools import combinations
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reply_menu as experiment
from reply_menu import replay, first, study, require
from reply_value_score import SCOPES, DEALS, families, resample, _summaries, check, score


def vote(actual, forecast, delta):
    """Permute the matched subset within the worlds reaching this switch."""
    require(len(forecast) == len(delta) == 4 and np.isfinite(delta).all(), 'Wrong scenario set')
    if actual is None:
        return (0, 0., 0., 0, 0, 0)
    present = [i for i, pair in enumerate(forecast) if pair is not None]
    matches = [i for i in present if forecast[i] == actual]
    kinds = sum(all(a[1] == b[1] for a, b in zip(actual, forecast[i], strict=True)) for i in present)
    n = len(matches)
    def endorses(worlds):
        return float(sum(float(delta[i]) for i in worlds) > 0)
    yes = placebo = 0.
    if n:
        yes = endorses(matches)
        placebo = float(np.mean([endorses(subset) for subset in combinations(present, n)]))
    return (1, yes, placebo, n, len(present), kinds)


def gate(item, row, preview):
    code = row['choices']['both']
    require(row['choices']['release'] == (code & 240), 'Different opening')
    if row['issue'] or not (code & 15):
        require(item is None, 'Unexpected proposal')
        return (0, 0., 0., 0, 0, 0)
    require(item and 0 <= item['error'] <= 1e-5, 'Forecast drift')
    i = 8*row['starts'].index(code >> 4)
    j = study.EXTEND.index(code & 15)
    delta = np.asarray(preview['two'][i+j])-np.asarray(preview['two'][i])
    return vote(item['actual'], item['forecast'], delta)


def report():
    header = experiment.inputs()
    n, digest = replay.pin(experiment.OUTPUT)
    require(n == 144, 'Incomplete menu archive')
    rows = {}
    largest = 0.
    for grid in 'ab':
        evidence, _, _ = first.pins(grid)
        for start in range(0, DEALS, first.WIDTH):
            stem = f'{grid}-{start}'
            data = json.loads((experiment.OUTPUT/(stem+'.json')).read_bytes())
            require(data['meta'] == dict(**header, grid=grid, start=start), 'Wrong menu batch')
            pre = json.loads((study.OUTPUT/(stem+'.preview.json')).read_bytes())
            rates = [gate(item, row, p) for item, row, p in zip(
                data['result'], pre['rows'], pre['previews'], strict=True)]
            largest = max([largest]+[x['error'] for x in data['result'] if x])
            batch = study.verify(study.OUTPUT, grid, start, first.OUTPUT, evidence, 'click-dev-e1517-'+grid)
            for row, rate in zip(batch, rates, strict=True):
                check(row)
                a, b = row['both'], row['release']
                require(a['winner'] and b['winner'] and bool(a['changes'][1]) == bool(rate[0]),
                        'Changed real comparison')
                key = row['index'], grid, row['corp']
                require(key not in rows, 'Duplicate')
                rows[key] = (*rate, a['winner']=='runner', b['winner']=='runner')
    require(len(rows) == 864 and replay.pin(experiment.OUTPUT) == (n, digest), 'Changed menus')
    keys = families()
    draws = resample(keys, draws=10000)

    def summarize(foes, grids='ab'):
        group = [rows[i, g, f] for i in range(DEALS) for g in grids for f in foes]
        used, q, p, same, present, kinds, a, b = np.asarray(group, dtype=float).T
        d = a-b
        require(not np.any(d[used == 0]), 'Outcome changed before the proposed switch')
        matched = (same > 0).astype(float)
        contrasts = {k.replace('near', 'rule'): v for k, v in score(q, p, a, b).items()}
        contrasts.update(any_match_vs_release=matched*d, no_match_vs_release=(1-matched)*d,
                         rule_vs_any_match=(q-matched)*d)
        effects = _summaries(keys, draws, {k: v.reshape(DEALS, -1).mean(1) for k, v in contrasts.items()})
        for effect in effects.values():
            del effect['leave_one_family_pp']
        def part(mask):
            return dict(starts=int(mask.sum()), added=int((d[mask]>0).sum()), lost=int((d[mask]<0).sum()))
        return dict(starts=len(group), switches=int(used.sum()), simulated=int(present.sum()),
                    pair_matches=int(same.sum()), kind_matches=int(kinds.sum()),
                    histogram=dict(Counter(map(int, same[used==1]))),
                    any_kind=int((kinds > 0).sum()), any_match=part(matched==1),
                    no_match=part((used==1) & (matched==0)), follow=part(q==1),
                    both=int(a.sum()), release=int(b.sum()), rule=int((b+q*d).sum()),
                    shuffled=float((b+p*d).sum()), effects=effects)

    return dict(digest=digest, max_error=largest, **{k: summarize(v) for k, v in SCOPES.items()},
                grids={g: summarize(SCOPES['transfer'], g) for g in 'ab'})


def verified():
    import reply_switch
    audit = reply_switch.report()
    results = report()
    require(audit['digest'][0] == 144 and audit['real'] == results['all']['switches']
            and audit['max_error'] <= 1e-5, 'Incomplete independent switch audit')
    repairs = {}
    for label, folder in [('menu', experiment.OUTPUT), ('switch', reply_switch.OUTPUT)]:
        repairs[label] = sorted(p.name for p in folder.glob('*.json')
                                if json.loads(p.read_bytes()).get('original_batch'))
    return dict(results=results, audit=audit, original_batches=repairs)


if __name__ == '__main__':
    print(json.dumps(verified(), sort_keys=True, allow_nan=False))
