"""E1259. Install only after the ordinary simulator and TypeScript gates.

The controller verifies coverage and the selected mask from the same
committed markers used for an interrupted training prefix.
"""
from contextlib import ExitStack,contextmanager
from pathlib import Path
import re
from unittest.mock import patch

from stock_gate import require


JOBS = ('stitch-a','stitch-b')


def assignment(device,slot):
    require(type(device) is type(slot) is int and device in (0,1) and slot in (0,1),
            'Invalid Stitch assignment')
    return device!=slot


def verify(proof,device,i,smoke,*,slot,log):
    enabled = assignment(device,slot)
    require(type(i) is int and type(smoke) is bool and 0<=i<(4 if smoke else 40)
            and type(proof) is dict and set(proof)=={'device','slot','enabled','iteration','blocks',
                'rollout_sha256','behavior_sha256','population','passes'}
            and all(type(proof[k]) is int for k in ('device','slot','iteration','blocks'))
            and (proof['device'],proof['slot'],proof['iteration'])==(device,slot,i)
            and proof['enabled'] is enabled,'Missing Stitch assignment')
    update,timer = log[-4],log[-1]
    n = proof['blocks']
    require(n==timer['shared']['blocks']>0 and timer['shared']['device']==('cpu' if smoke else 'cuda')
            and timer['effective_lr']==3e-6 and update['games']==(2 if smoke else 432)
            and update['iteration']==i and update['teacher_free'] is True
            and all(p['ppo']['choices']==update['decisions']>0 and p['ppo']['padding']['steps']['allocated']==16*n
                    for p in log[-3:-1]) and type(proof['passes']) is list and len(proof['passes'])==2,
            'Inconsistent Stitch coverage')
    def pin(x):
        return type(x) is str and re.fullmatch('[0-9a-f]{64}',x)
    require(pin(proof['population']) and all(pin(proof[k]) and proof[k]==update[k]
            for k in ('rollout_sha256','behavior_sha256')),'Invalid Stitch inputs')
    for j,p in enumerate(proof['passes']):
        require(type(p) is dict and set(p)=={'order','bundles','runner','corp','short','round','joins',
                                            'cuts','batches','calls'} and pin(p['order'])
                and all(type(v) is int and v>=0 for k,v in p.items() if k!='order')
                and p['runner']+p['corp']==n and min(p['runner'],p['corp'])>0
                and p['bundles']==n-p['joins'] and p['joins']==p['short']<=3*p['runner']//4
                and p['round']<=16*p['runner']-(p['runner']-p['joins'])
                and p['cuts']==p['round' if enabled else 'short']
                and p['batches']==p['calls']==(n+63)//64==timer['shared']['passes'][j]['steps']
                and all(p[k]==proof['passes'][0][k] for k in p if k!='order'),
                'Incorrect Stitch boundaries or pass counts')


@contextmanager
def install(folder,slot,queue,device):
    import duplex_worker
    import stitch_memory as memory
    enabled = assignment(device,slot)
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    lane = Path(info['commands'][slot][1])
    cursor = info['starts'][slot]
    require(lane.name==f'lane{slot}' and lane.parent.name==JOBS[device]
            and type(smoke) is bool and type(cursor) is int and 0<=cursor<=info['rounds']
            and info['rounds']==(4 if smoke else 40),'Wrong Stitch worker')
    create,publish = duplex_worker._Gate,queue.receipt
    pending = None

    def attach(*args,**kwargs):
        gate = create(*args,**kwargs)
        import stream_epoch
        prepare = stream_epoch.prepare

        def checked(args,sequences,spec,teacher_free,shared):
            nonlocal pending
            require(pending is None and gate.index==2*cursor+slot and teacher_free is shared is True
                    and len(sequences)==(4 if smoke else 864) and args.epochs==2 and args.lr==3e-6
                    and args.output==lane and args.device==('cpu' if smoke else 'cuda'),
                    'Wrong Stitch staging boundary')
            cache,ordered = prepare(args,sequences,spec,teacher_free,shared)
            require(gate.step==3 and ordered.plan.layout.cache is cache
                    and cache.targets.device.type==args.device,'Unexpected Stitch cache')
            layout = memory.Layout(cache,sequences,enabled)
            pending = dict(device=device,slot=slot,iteration=cursor,enabled=enabled,
                           blocks=len(layout.blocks),population=layout.population,passes=[])
            return cache,memory.Passes(ordered,layout,pending)

        hooks.enter_context(patch.object(stream_epoch,'prepare',checked))
        return gate

    def receipt(path,row):
        nonlocal pending,cursor
        require(path==lane/f'{cursor:04d}.ready.json' and 'stitch' not in row and pending is not None,
                'Missing or repeated Stitch marker')
        log = row['log']
        proof = dict(pending,**{k:log[-4][k] for k in ('rollout_sha256','behavior_sha256')})
        verify(proof,device,cursor,smoke,slot=slot,log=log)
        publish(path,dict(row,stitch=proof))
        pending = None
        cursor += 1

    with ExitStack() as hooks,patch.object(duplex_worker,'_Gate',attach),patch.object(queue,'receipt',receipt):
        yield
        require(pending is None and cursor==info['rounds'],'Unpublished Stitch pass')
