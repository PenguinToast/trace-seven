"""E1489. Use the same normalized menu for proposal and support checks.

Keep E1487's original actor, games, horizon, seeds and raw results.
Accept the original readback as well as the new validation revision.
Run fork_horizon_check.py a or b to resume an unattended grid.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_horizon as base
from fork_horizon import _bind, shift, require, regular


def proposals(label,job,fork):
    p,q = fork['p'],fork['q']
    tv,moves = shift.pair(p,q,base.key(label,job))
    require(tv==fork['tv'] and moves==fork['moves'] and len(set(moves))==2,
            'Changed residual sample')
    # Float32 softmax can round both largest entries to exactly 1 while
    # smaller entries differ. Compare the normalized probability supports.
    if tv:
        _,lost,gained = shift.residual(p,q)
        a,b = moves
        require(lost[a]>0 and gained[b]>0 and lost[b]==gained[a]==0,'Wrong probability supports')
    return moves


def validate(label,config,data):
    require(set(data)==set(shift.ARMS),'Missing schedule')
    jobs = config['jobs']
    before,one,two = [data[a] for a in shift.ARMS]
    require(all(len(r['rows'])==len(jobs) for r in (before,one,two))
            and before['later']==0 and 0<=one['later']<=two['later'],'Invalid follow-through')
    for i,job in enumerate(jobs):
        a,b,c = rows = [r['rows'][i] for r in (before,one,two)]
        require(a['prefix']==b['prefix']==c['prefix'] and a['fork']==b['fork']==c['fork'],
                'Changed opening')
        fork = a['fork']
        if fork:
            moves = proposals(label,job,fork)
        else:
            require(a==b==c,'Changed untriggered game')
            moves = [-1]
        for r in rows:
            require(len(r['ends'])==len(moves) and all(
                shift.observed(e) and e['i']==i and e['world']==-1 and e['candidate']==m
                and e['branch']==('actual' if fork else 'live') for m,e in zip(moves,r['ends'])),
                'Missing or swapped outcome')


def identity(origin):
    source = regular(Path(__file__).resolve()).read_bytes().replace(b'\r\n',b'\n')
    return dict(base.identity(origin),validator=sha256(source).hexdigest())


_checked = _bind(base.read,validate=validate)


def read(path,stamp,config):
    # Never rewrite a published batch. Run the new support test on both.
    old = {k:v for k,v in stamp.items() if k!='validator'}
    stored = json.loads(regular(path).read_bytes())['stamp']
    require(stored==old or stored==stamp,'Unrecognized validator')
    return _checked(path,stored,config)


collect = _bind(base.collect,validate=validate)
run = _bind(base.run,identity=identity,read=read,collect=collect)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid',choices=('a','b'))
    run(cli.parse_args().grid)
