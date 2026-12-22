"""Score E1487 only after the full two-round field has been validated."""
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_horizon as trial
import fork_horizon_check as checked
from fork_horizon import require, FIELD
from turn_shift_score import effects
from turn_precision import summarize


def measure(rows):
    # validate() already proved that both moves and the prefix agree.
    f = rows[0]['fork']
    caps = sum(e['winner'] is None for row in rows for e in row['ends'])
    counts = dict(played=sum(len(row['ends']) for row in rows),caps=caps)
    if not f:
        return effects(0, [(0,0)]*3), counts
    values = [[int(e['winner']=='runner') for e in row['ends']] for row in rows]
    # One capped result can change a two-vs-one difference by at most
    # the probability transported at the opening. Include both schedules.
    unknown = sum(e['winner'] is None for row in rows[1:] for e in row['ends'])
    return effects(f['tv'],values), dict(**counts,roots=1,
                 nonzero=int(f['tv']>0),cap_bound=100*f['tv']*unknown)


def score(records):
    expected = {(o,i,r) for o in trial.ORIGINS for i in range(144) for r in FIELD}
    require(set(records)==expected, 'Incomplete learner field')
    groups = dict(transfer=FIELD[:2], **{f:(f,) for f in FIELD})
    tables = {}
    for name,rivals in groups.items():
        tracked = [(i,o,r,*v) for (o,i,r),v in records.items() if r in rivals]
        counts = Counter()
        for _,_,_,_,count in tracked:
            counts.update(count)
        table = summarize([(i,v) for i,_,_,v,_ in tracked])
        require(table['openings']==144 and table['games']==len(rivals)*576,'Lost opening')
        table['cap_bound_pp'] = counts.pop('cap_bound',0.)/table['games']
        table['counts'] = dict(counts)
        table['per_learner'] = {origin:sum(v['two_one'] for _,o,_,v,_ in tracked if o==origin)
                                /(144*len(rivals)) for origin in trial.ORIGINS}
        tables[name] = table
    return tables


def report():
    records,hashes = {},{}
    for origin in trial.ORIGINS:
        stamp = checked.identity(origin)
        for start in range(0,144,trial.WIDTH):
            config = trial.schedule(origin,start)
            path = trial.ROOT/origin[0]/f'{origin}-{start}.json'
            doc = checked.read(path,stamp,config)
            hashes[path.name] = doc['hash']
            for i,job in enumerate(config['jobs']):
                key = origin,job['index'],job['corp']
                require(key not in records,'Repeated opening')
                records[key] = measure([doc['data'][a]['rows'][i] for a in trial.shift.ARMS])
    return dict(completed=trial.digest(hashes),tables=score(records))


if __name__=='__main__':
    print(json.dumps(report(),sort_keys=True,allow_nan=False))
