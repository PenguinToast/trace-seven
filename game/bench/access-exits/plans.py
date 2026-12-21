"""Count two-site access plans from recorded whole games or summarize archived turns."""
import argparse
import gzip
import json
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
arms = ('B', 'Release', 'Final')
main = ('nrdb', 'reboot')


def targets(action):
    if action['kind'] != 'continue' or not action.get('movement'):
        return
    current = action['movement']['server']
    path = action.get('sequence', [])
    first = False
    for step in path:
        verb, _, server = step.partition(' ')
        if not first and verb in ('jack', 'reward', 'stop'):
            return
        if verb != 'access':
            continue
        if not first:
            if server != current:
                return
            first = True
        elif server != current:
            return current, server


def extract(game, arm, panel):
    counted = set()
    for action in game['decisions']:
        turn = action['turn']
        if turn in counted or not (pair := targets(action)):
            continue
        counted.add(turn)
        d = int(action['key'].split('.')[0])
        runs = [r for r in game['runs'] if r['turn'] == turn]
        first = max(i for i, r in enumerate(runs) if r['decision'] <= d)
        runs = runs[first:]
        assert len({r['decision'] for r in runs}) == len(runs)
        assert runs[0].get('finish', d) >= d
        s = game['summary']
        row = dict(arm=arm, panel=panel, seed=game['seed'], turn=turn, decision=d,
                   sites=pair, movement=action['movement'], plan=action['sequence'], runs=runs)
        for name in ('accesses', 'steals'):
            row[name] = [e for e in game[name] if e['turn'] == turn and e['decision'] >= d]
        if s['turns'] == turn and s['winner'] == 'runner':
            row['wonAt'] = s['decisions'] - 1
        yield row


def outcomes(row):
    here, there = row['sites']
    first, *later = row['runs']
    later_ids = {r['decision'] for r in later}

    def successful(run, site):
        return run['kind'] == 'success' and run['server'] == site

    def receipts(name):
        a = [r for r in row[name] if r.get('site') == here and r.get('run') == first['decision']]
        b = [r for r in row[name] if r.get('site') == there and r.get('run') in later_ids]
        return a, b

    a, b = receipts('accesses')
    u, v = receipts('steals')
    won = not later and any(r['decision'] == row.get('wonAt') for r in u)
    both = bool(a and b)
    return {
        'both runs successful': successful(first, here) and any(successful(r, there) for r in later),
        'both accesses logged': both, 'first win': won, 'both accesses or first win': both or won,
        'first only': bool(u and not v), 'later only': bool(v and not u), 'both steals': bool(u and v),
    }


def display(rows):
    groups = {'primary': main, **{p: (p,) for p in (*main, 'new', 'oldr', 'adam')}}
    print('panel,arm,games with plan,turns,' + ','.join(outcomes(rows[0])))
    for name, panels in groups.items():
        for arm in arms:
            if arm == 'Release' and not set(panels).intersection(main):
                continue
            games = [r for r in rows if r['arm'] == arm and r['panel'] in panels]
            values = list(map(outcomes, games))
            print(name, arm, len({r['seed'] for r in games}), len(games),
                  *(sum(v[k] for v in values) for k in outcomes(rows[0])), sep=',')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--arm', choices=arms, help='extract plans from play.mjs output on stdin')
    args = parser.parse_args()
    if args.arm:
        with gzip.open(here / 'deals.jsonl.gz', 'rt') as f:
            panels = {r['seed']: r['panel'] for r in map(json.loads, f)}
        for game in map(json.loads, sys.stdin):
            for row in extract(game, args.arm, panels[game['seed']]):
                print(json.dumps(row, separators=(',', ':')))
    else:
        with gzip.open(here / 'plans.jsonl.gz', 'rt') as f:
            display(list(map(json.loads, f)))
