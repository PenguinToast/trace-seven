"""E570. Compare colder sampling against the usual .6 on two frozen Scratch parents.

From game/ run python -IB bench/neural/choice_temperature.py .neural/choice-e570
after both temperatures and both independent development streams finish.
"""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference, family_effects, matched_panels
from dual_report import require
from queue_warm import PAST_SHA
from scorecard import FINAL, SIDES, TRANSFER, paired
from span_parents import PARENTS


def stats(old, new, side, opponents):
    def key(opp):
        return ('net', opp) if side == 'corp' else (opp, 'net')
    keys = tuple(map(key, opponents))
    before, after = [paired(d, side, opponents) for d in (old, new)]
    changes = Counter((a.winners[k] == side, b.winners[k] == side)
                      for a, b in zip(old, new, strict=True) for k in keys)
    caps = [sum(k in d.capped for d in block for k in keys) for block in (old, new)]
    require(before['hard_wins'] == after['hard_wins'], 'Control count changed')
    return dict(games=before['games'], before=before['wins'], after=after['wins'],
                hard_control=before['hard_wins'], gained=changes[False, True], lost=changes[True, False],
                caps=caps, **difference(new, old, side, opponents))


def summary(old, new):
    groups = {**{r: (r,) for r in FINAL}, 'transfer': TRANSFER, 'medium_guarded': ('medium', 'guarded')}
    rows = {seat: {k: stats(old, new, seat, opponents) for k, opponents in groups.items()} for seat in SIDES}
    families = {seat: {k: family_effects(new, old, seat, groups[k]) for k in ('transfer', 'hard')}
                for seat in SIDES}
    return dict(rows=rows, families=families)


def timings(folder, warm, controls):
    seconds = 0.
    for rival in FINAL:
        log = [json.loads(line) for line in (folder/(rival+'.log')).read_text().splitlines()]
        device, = [r for r in log if 'device' in r]
        cache, = [r for r in log if 'control_cache_hits' in r]
        n = 144 if rival == 'hard' else 288
        require(device['device'] == 'cpu' and device['prints'] == 613 and
                cache['control_reference'] == controls[rival] and cache['control_games'] == n and
                cache['challenger_games'] == 288 and cache['control_cache_hits'] == (n if warm else 0),
                'Unexpected execution, control reuse or challenger coverage')
        elapsed = log[-1].get('seconds')
        require(type(elapsed) in (float, int) and math.isfinite(elapsed) and elapsed > 0,
                'Missing or invalid panel duration')
        seconds += elapsed
    return seconds


def report(root):
    groups = {}
    all_old, all_new = [], []
    shared, controls = None, set()
    for name in 'ab':
        before, after = (root/f'{name}-{t}' for t in (.6, .3))
        change, cold, ordinary, new, old = matched_panels(after, before)
        expected = dict(checkpoint=PARENTS['span-'+name]['checkpoint'], seed=17, deals='choice-e570-'+name+'-dev',
                        pool='dev', version=2, past=PAST_SHA, sample=True, manual=True, search=0, runtime='bun',
                        workers=6, parallel=144, games=144, start=0, deterministic=True, binary=True,
                        selective=False, split_controls=True, max_steps=6000, headless=True, groups=1,
                        profiles={'net':'manual-compact-9-pass'}, refinement=None, routes=False)
        require(change == 'temperature' and cold['temperature'] == .3 and ordinary['temperature'] == .6
                and all(cold[k] == v for k,v in expected.items()), 'Changed E570 settings or ancestry')
        protocol = {k:v for k,v in cold.items() if k not in ('checkpoint', 'controls', 'deals')}
        if shared is None:
            shared = protocol
        require(shared == protocol and len(new) == len(old) == 144, 'Different protocols or missing games')
        block = set(cold['controls'].values())
        require(len(block) == 4 and None not in block and not block & controls, 'Wrong isolated controls')
        controls.update(block)
        seconds = [timings(folder, (i == 1) == (name == 'a'), cold['controls'])
                   for i, folder in enumerate((before, after))]
        groups[name] = dict(**summary(old, new), settings=cold, seconds=seconds)
        all_old.extend(old)
        all_new.extend(new)
    return dict(parents=groups, combined=summary(all_old, all_new),
                note='Challenger .3 minus .6. Separate deal streams per parent. Paired intervals cluster by '
                     'deal, conditional on the two fixed parents. Step caps count as nonwins.')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    print(json.dumps(report(p.parse_args().folder), allow_nan=False))
