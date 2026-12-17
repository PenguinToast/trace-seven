"""Check and compare matched development audits for known R&D repeats."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from run_audit import OPPONENTS, jobs


def metrics(game, agendas):
    outcome = game['outcome']
    counts = Counter(games=1, wins=int(outcome.get('winner') == 'runner'))
    if not outcome.get('winner'):
        if not outcome.get('step_cap'):
            raise ValueError('Missing terminal outcome')
        counts['capped'] += 1
        return counts
    for r in game['audit']['runs']:
        before = r.get('before')
        if r['server'] != 'rd' or r['kind'] != 'basic' or not before:
            continue
        if before['rdSucceeded']:
            counts.update(repeats=1, repeat_steals=int(bool(r['steals'])))
        top = before.get('rdKnownTop')
        if not before['rdSucceeded'] or before['roots'] or not top or top in agendas:
            continue
        rd = r['rd']
        counts.update(selected=1, retained=int(before['rdRetained']), same_title=int(rd['knownTopRead']),
                      further=rd['further'], uncertain=rd['uncertain'], roots=rd['root'],
                      top_reads=rd['top'], successes=int(r['success']), steals=int(bool(r['steals'])))
    if counts['selected']:
        counts['games_affected'] += 1
    return counts


def compare(left, right):
    plans = [json.loads((d / 'plan.json').read_bytes()) for d in (left, right)]
    penalties = [p.pop('rd_penalty') for p in plans]
    plan = plans[0]
    if (plan != plans[1] or plan['config']['pool'] != 'dev' or penalties[0] != 0
            or not math.isfinite(penalties[1]) or penalties[1] <= 0 or tuple(plan['opponents']) != OPPONENTS):
        raise ValueError('Expected two matched development panels varying only the repeat penalty')
    catalog = Path(__file__).resolve().parents[2] / 'data' / 'cards.json'
    agendas = {c['id'] for c in json.loads(catalog.read_bytes()) if c['type'] == 'agenda'}
    pairs, schedules = {}, {}
    for o in OPPONENTS:
        arms = []
        for folder in (left, right):
            with (folder / f'{o}.jsonl').open(encoding='utf8') as stream:
                arms.append([json.loads(line) for line in stream])
        rows = []
        for job, a, b in zip(jobs(o, plan['start'], plan['games']), *arms, strict=True):
            for row in (a, b):
                g = row['outcome']
                idx = job['index']
                lineup = g['lists'], g['schedule'], g['corp'], g['runner']
                if (any(row[k] != v for k, v in job.items()) or schedules.setdefault(idx, lineup) != lineup
                        or row['deal'] != f"{plan['config']['seed']}/{idx}"):
                    raise ValueError('Unmatched deal')
            if job['runner'] == 'net':
                rows.append((metrics(a, agendas), metrics(b, agendas)))
            elif a != b:
                raise ValueError('Corp negative control changed')
        pairs[o] = rows

    def result(opponents):
        wins = []
        totals = [Counter(), Counter()]
        for block in zip(*(pairs[o] for o in opponents), strict=True):
            wins.append(statistics.mean(b['wins'] - a['wins'] for a, b in block))
            for a, b in block:
                totals[0].update(a)
                totals[1].update(b)
        delta = statistics.mean(wins)
        interval = None
        if len(set(wins)) > 1:
            half = 1.96 * statistics.stdev(wins) / math.sqrt(len(wins))
            interval = [max(-1., delta-half), min(1., delta+half)]
        return dict(delta=delta, paired95=interval, base=totals[0], adjusted=totals[1])

    return dict(penalty=penalties[1], **{o: result([o]) for o in OPPONENTS},
                transfer=result([o for o in OPPONENTS if o != 'hard']))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('adjusted', type=Path)
    a = p.parse_args()
    print(json.dumps(compare(a.base, a.adjusted), indent=2, allow_nan=False))
