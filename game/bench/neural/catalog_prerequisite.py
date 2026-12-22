"""E1502. Replay only Runner hands with events never offered in E1490.

From operator game/ with E1490 CPU settings run catalog_prerequisite.py.
Select by completed exposure data, never change a choice. No learned
action, reward, sampler, or hidden-information input depends on this.
"""
from collections import Counter
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_exposure as ex
from catalog_exposure import game, regular, require, trial, wide

DIGEST = '13e6c86f168224102bd713f52715023dca41dfc9ad41ddb97d1c5086bbfffa27'


def inputs():
    require(ex.run(True)['digest'] == DIGEST, 'Different sealed training data')
    counts, rows = {}, []
    for i in range(8):
        proof = json.loads(regular(ex.ROOT/f'{i}.json').read_bytes())
        src = trial.folder(i)
        seal = json.loads(regular(src/'verified.json').read_bytes())
        tape = json.loads(regular(src/'games.json').read_bytes())
        report = proof['report']
        require(proof['key']['seal'] == game.hash_json(seal)
                and proof['digest'] == game.hash_json([proof['key'],report])
                and game.hash_json(tape) == seal['receipt']['tape']
                and tape['ends'] == report['ends'], 'Changed tape')
        for pair, hand, moves, end in zip(tape['pairs'], report['totals'], tape['choices'], tape['ends'], strict=True):
            rows.append((pair, hand, moves, end))
            for k in pair['runner']['cards']:
                h, o, s = hand.get(k, (0, 0, 0))
                counts.setdefault(k, Counter()).update(registered=1, held=int(h>0), offered=o, selected=s)
    missed = {k: r for k,r in sorted(counts.items()) if r['offered'] == 0}
    require(len(missed) == 9 and all(r['held'] for r in missed.values()), 'Unexpected unoffered set')
    batch = dict(events=sorted(missed), pairs=[], hands=[], choices=[], ends=[])
    for pair, hand, moves, end in rows:
        visible = {k: hand[k][0] for k in missed if k in hand}
        if visible:
            batch['hands'].append(visible)
            batch['pairs'].append(pair)
            batch['choices'].append(moves)
            batch['ends'].append(dict(end, deal=len(batch['ends'])))
    require(sum(map(len, batch['hands'])) == sum(r['held'] for r in missed.values()), 'Lost exposure')
    return batch, missed


def report():
    batch, missed = inputs()
    field = wide.field
    with TemporaryDirectory() as tmp:
        path = Path(tmp).resolve()
        rules = path/field.NEW
        require(field.stage(rules, field.NEW) == field.EXPECTED[field.NEW], 'Changed engine')
        src = path/'observer.json'
        src.write_text(json.dumps(batch), encoding='utf8')
        turns = json.loads(subprocess.check_output(
            [*game.command(shutil.which('bun'), rules, 'catalog_prerequisite'), src], timeout=900))
        field.current(rules)
    require(len(turns) == len(batch['pairs']) and all(turns), 'Incomplete turn field')
    def group(rows):
        return dict(turns=len(rows), menus=sum(r['menus'] for r in rows),
                    counts=[sum(r['best']==k for r in rows) for k in range(4)])
    all_turns = sum(turns, [])
    opening = [r for r in all_turns if r['opening']]
    fresh = [r for r in opening if r['clicks'] >= 4 and r['start'] == 0]
    return dict(missed=missed, games=len(turns), steps=sum(e['steps'] for e in batch['ends']),
                total=group(all_turns), opening=group(opening), fresh=group(fresh), evidence=game.hash_json(turns))


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True))
