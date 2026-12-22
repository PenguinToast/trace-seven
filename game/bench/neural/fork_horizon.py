"""E1487. Does the single-line update change how moves fit across rounds?

On the E1484 trusted CPU operator run fork_horizon.py --pilot. Then use
fork_horizon.py a and fork_horizon.py b. Each publishes 48-game batches
and can resume. Opening probabilities come only from Runner-visible data.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0,str(HERE))
from async_snapshot import _claim
from checkpoint_window import regular, require
from fork_receipt import ORDER
from peer_follow import save
from span_window import _bind
import turn_blocks as blocks
from turn_field import policy
from turn_horizon import FIELD, Rollout, evaluate
import turn_shift as shift

ROOT = Path('.neural/fork-horizon-e1487')
ORIGINS = ('a0','b0','a1','b1')
FILES = {
    'traverse-field-e1343':'a106d8e6f95f13ae249d9b0738bc288a93df68b7f497bcdec3c5ccd0529d027e',
    'planning-field-e1369/forkfirst':'046ae5bbb17bbda5370f1f8e3781b7f90f955b0cf99243ae5daba5d6a692cfa0',
    'planning-field-e1369/forksecond':'13004c423f2b1103c36efc005dad587bae0d1eb75a6ffc074b8f88e7ec44ac55',
}
LIMIT = 3000
WIDTH = 16


def checkpoints(origin):
    require(origin in ORIGINS, 'Unknown learner')
    job,lane = 'traverse-'+origin[0],'lane'+origin[1]+'-'
    selected = {}
    for i,(name,pin) in enumerate(FILES.items()):
        folder = Path('.neural')/name
        raw = regular(folder/'through-120.json').read_bytes()
        require(sha256(raw).hexdigest()==pin, 'Changed midpoint')
        doc = json.loads(raw)
        row = doc['panels'][job]
        if i==0:
            parent,ref = row[lane+'0']['sha'],doc['reference']
            arm = 'ordinary'
        else:
            arm = ORDER[job][i-1]
            require(doc['treatment'][job]==arm and doc['wave']==i-1 and doc['through']==120
                    and row[lane+'0']['sha']==parent and doc['reference']==ref, 'Mismatched parent')
        if arm in ('ordinary','single'):
            key = row[lane+'120']['sha']
            selected[arm] = (key,folder/'weights'/(key+'.pt'))
    require(set(selected)=={'ordinary','single'}
            and len({parent,*(s[0] for s in selected.values())})==3, 'Repeated policy')
    return selected


def actors(origin):
    nets = []
    selected = checkpoints(origin)
    for arm in ('ordinary','single'):
        pin,file = selected[arm]
        net = policy(regular(file),pin,'manual-compact-9-pass')
        state = torch.load(file,map_location='cpu',weights_only=True)
        require(state['metadata']['teacher_free'] is True and
                state['config']==dict(width=192,depth=3,mechanics=True),'Unexpected model')
        nets.append(net.requires_grad_(False))
    require(nets[0].spec==nets[1].spec, 'Different inputs')
    return nets


def schedule(origin,start,pilot=False):
    # Both shuffles and both lanes cover each anchor at each registration.
    require(origin in ORIGINS and start in range(0,144,WIDTH), 'Bad schedule')
    width = 2 if pilot else WIDTH
    jobs = [dict(index=i,corp=r,turn=(3,6)[(i+int(origin[1])+(origin[0]=='b'))%2])
            for i in range(start,start+width) for r in FIELD]
    return dict(seed=('fork-horizon-pilot-' if pilot else 'fork-horizon-dev-')+'e1487-'+origin[0],
                jobs=jobs,worlds=2,limit=LIMIT,replica=1)


def key(label,job):
    return label,job['index'],job['corp'],job['turn']


class Window(shift.Shift):
    def __init__(self,actors,config):
        original,alternate,arm,label = actors
        super().__init__((original,alternate,config['jobs'],arm,label),config)

    @torch.inference_mode()
    def predict(self,frames):
        live = frames[0]['branch']=='live'
        require(all(f['side']=='runner' and f['world']==-1
                    and f['branch']==('live' if live else 'actual') for f in frames), 'Wrong branch')
        if not live:
            # Both GRUs saw the actual prefix. Even when the alternate
            # acts, the returning ordinary policy observes the same game.
            return self.suffix(frames)
        raw = []
        with self.actor.register_forward_hook(lambda m,x,out: raw.append(out[0])):
            answers = Rollout.predict(self,frames)
        ids = [f['i'] for f in frames]
        rows = [shift.words(f['row']) for f in frames]
        memory = torch.stack([self.memory.get(i,self.zero) for i in ids])
        logits,_,_,after = self.late(*shift.batch_rows(rows,self.late.device,self.late.spec),
                                     hidden=memory,compute_belief=False)
        scores = [(x/.6).log_softmax(-1).numpy() for x in (raw[0],logits)]
        for j,(i,row,f) in enumerate(zip(ids,rows,frames,strict=True)):
            self.memory[i] = after[j].clone()
            trace = self.traces[i]
            trace.update(row.nbytes.to_bytes(4,'little'))
            trace.update(row)
            if not f['root']:
                trace.update(answers[j].to_bytes(4,'little'))
                continue
            n = f['count']
            require(f['main'] and all(np.isfinite(s[j,:n]).all() and
                    not np.isfinite(s[j,n:]).any() for s in scores), 'Unmatched menu')
            p,q = [np.exp(s[j,:n]).tolist() for s in scores]
            tv,moves = shift.pair(p,q,key(self.grid,self.refs[i]))
            self.forks[i] = dict(tv=tv,moves=moves,p=p,q=q,step=f['steps'])
            self.roots[i] = dict(self.roots[i],moves=moves)
            answers[j] = moves
        return answers

    def result(self):
        out = []
        for i,trace in enumerate(self.traces):
            fork = self.forks.get(i)
            moves = fork['moves'] if fork else [-1]
            ends = {m:e for (j,m),e in self.outcomes.items() if j==i}
            require(set(ends)==set(moves) and all(shift.observed(e) for e in ends.values()),
                    'Missing ends')
            out.append(dict(prefix=trace.hexdigest(),fork=fork,ends=[ends[m] for m in moves]))
        return out


play = _bind(evaluate,Rollout=Window)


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
            p,q = fork['p'],fork['q']
            tv,moves = shift.pair(p,q,key(label,job))
            require(tv==fork['tv'] and moves==fork['moves'] and len(set(moves))==2
                    and (not tv or (p[moves[0]]>q[moves[0]] and p[moves[1]]<q[moves[1]])),
                    'Wrong proposals')
        else:
            require(a==b==c,'Changed untriggered game')
            moves = [-1]
        for r in rows:
            require(len(r['ends'])==len(moves) and all(
                shift.observed(e) and e['i']==i and e['world']==-1 and e['candidate']==m
                and e['branch']==('actual' if fork else 'live') for m,e in zip(moves,r['ends'])),
                'Missing or swapped outcome')


def identity(origin):
    sources = [*shift.code(), 'turn_field.py','fork_horizon.py','fork_receipt.py']
    code = {p:sha256(regular(HERE/p).read_bytes().replace(b'\r\n',b'\n')).hexdigest() for p in sources}
    require(shift.reference_hash()==blocks.REFERENCE,'Changed turn referee')
    return dict(origin=origin,code=code,ref=blocks.REFERENCE,
                pins={k:v[0] for k,v in checkpoints(origin).items()},torch=str(torch.__version__))


def digest(value):
    return sha256(json.dumps(value,sort_keys=True,allow_nan=False).encode()).hexdigest()


def read(path,stamp,config):
    doc = json.loads(regular(path).read_bytes())
    require(doc['stamp']==stamp and doc['config']==config
            and doc['hash']==digest([stamp,config,doc['data']]), 'Changed block')
    validate(config['seed']+stamp['origin'][1],config,doc['data'])
    return doc


def collect(proc,origin,nets,config):
    label = config['seed']+origin[1]
    result = {}
    for arm in shift.ARMS:
        rows,count = play(proc,(*nets,arm,label),config)
        result[arm] = dict(rows=rows,later=count['later'])
    validate(label,config,result)
    return result


def run(grid):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1487)
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun,'--version']).strip()==b'1.4.4'
            and str(torch.__version__)=='2.9.1+cu130','Changed runtime')
    cmd = [bun,'--no-install','--no-env-file',HERE/shift.WORKER]
    pilot = grid is None
    if not pilot:
        folder = ROOT/grid
        require(folder.resolve()==folder.absolute(),'Linked folder')
        folder.mkdir(exist_ok=True,parents=True)
        lock = _claim(folder)
    begin = perf_counter()
    with subprocess.Popen(cmd,cwd=HERE.parents[1],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                          text=True,encoding='utf8') as worker:
        try:
            order = ['a0'] if pilot else [grid+'0',grid+'1']
            for origin in order:
                stamp = identity(origin)
                nets = actors(origin)
                if pilot:
                    config = schedule(origin,0,True)
                    same = collect(worker,origin,(nets[0],nets[0]),config)
                    require(all(same[a]['rows']==same['parent']['rows'] for a in shift.ARMS)
                            and any(r['fork'] for r in same['parent']['rows'])
                            and all(not r['fork'] or not r['fork']['tv'] for r in same['parent']['rows']),
                            'A/A divergence')
                    trial = collect(worker,origin,nets,config)
                    require(any(r['fork'] and r['fork']['tv']>0 for r in trial['parent']['rows'])
                            and trial['two']['later']>trial['one']['later']>0,'Missing A/B branches')
                    print('Pilot',digest(same),digest(trial),round(perf_counter()-begin,2))
                    continue
                for start in range(0,144,WIDTH):
                    config = schedule(origin,start)
                    path = folder/f'{origin}-{start}.json'
                    if not path.exists():
                        data = collect(worker,origin,nets,config)
                        require(stamp==identity(origin),'Inputs changed during play')
                        save(path,dict(stamp=stamp,config=config,data=data,
                                       hash=digest([stamp,config,data])),exclusive=True)
                    doc = read(path,stamp,config)
                    print(origin,start,doc['hash'],round(perf_counter()-begin,2),flush=True)
            worker.stdin.close()
            require(worker.wait(timeout=20)==0,'Worker failed')
        finally:
            if worker.poll() is None:
                worker.kill()
            if not pilot:
                lock.close()


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid',nargs='?',choices=('a','b'))
    cli.add_argument('--pilot',action='store_true')
    args = cli.parse_args()
    require(args.pilot==(args.grid is None),'Choose a pilot or grid')
    run(args.grid)
