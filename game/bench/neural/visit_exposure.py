"""E1253. Count E1251 triggers on unmodified verified E1168 self-play.

A changed draw could change every later observation. Only the first trigger
per game estimates exposure under unchanged play. No new moves are chosen.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import list_gradient as replay
from dual_report import require
from repeat_visits import Visits, VISIT, MIX
from turn_capture import source, BASE, PIN


def measure(pairs):
    counts, kinds = Counter(), Counter()
    for i,pair in enumerate(pairs):
        counts['games'] += 1
        visits = Visits()
        hit = False
        for seat, rows in zip(('corp','runner'),pair,strict=True):
            counts[seat+'_rows'] += len(rows)
            first = True
            for row in rows:
                if row[1] <= 1:
                    continue
                counts[seat+'_voluntary'] += 1
                if visits.observe((i,seat),row):
                    counts[seat+'_rows_eligible'] += 1
                    if first:
                        counts[seat+'_tapes_eligible'] += 1
                        moves = row[52+32*int(row[0]):-int(row[0])].reshape(-1,36)
                        kinds[seat+'/'+'-'.join(map(str,sorted(set(map(int,moves[:,1])))))] += 1
                        first = False
                        hit = True
        counts['games_eligible'] += int(hit)
    return counts,kinds


def report():
    course, jobs, registrations = source.inputs()
    records = source.metadata(course,jobs)
    old = source.read(BASE,PIN)
    source.validate(records,registrations,old)
    replay.actor.pinned(source.EXE,source.ACTOR)
    result = []
    for i,(_,_,_,_,work,moves,evidence) in enumerate(jobs):
        seats = replay.replay(source.EXE,work,moves,evidence,source.ORDINARY,both=True)
        counts, menus = measure(seats)
        require(counts['games'] == 430 and counts['runner_voluntary'] == old[i,...,source.COUNT].sum()
                and counts['runner_rows']+counts['corp_rows'] == sum(map(len,moves[:430])),
                'Incomplete voluntary tapes')
        result.append(dict(counts=counts,menus=menus))
        del seats
        print('Verified',i,counts['games_eligible'],file=sys.stderr,flush=True)
    replay.actor.pinned(source.EXE,source.ACTOR)
    return dict(source=PIN, visit=VISIT, mix=MIX, slots=result)


if __name__ == '__main__':
    result = json.dumps(report(),allow_nan=False,sort_keys=True)
    print(result)
    print(sha256(result.encode()).hexdigest(),file=sys.stderr)
