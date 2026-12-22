"""E1474. Isolate Runner's direct use of registered card titles on turns one and two."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import list_play as base
from list_play import (FIELD, ORIGINS, WIDTH, LIMIT, _bind, _lineup, arena, evidence, families, regular,
                       require, schedule, WorkerPool)


ROOT = Path('.neural/list-window-e1474')
BASE = '98ab5dd595b97f5ab60d0c543ae08ba1b0f1fd915f7bdb02ad559ad8965734be'
ARMS = ('open','first','second','both')
TURNS = ((),(1,),(2,),(1,2))


def identity(origin, pilot=False):
    spec = base.identity(origin,pilot)
    require(spec['code'] == BASE, 'Changed E1448 source')
    spec['config']['seed'] = ('window-pilot-e1474-' if pilot else 'window-dev-e1474-') + origin[0]
    code = sha256(regular(Path(__file__)).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
    return dict(spec, base=BASE, code=code)


def anonymize(state, board, actions, active):
    require((state[:,0] == 1).all() and active.shape == (len(state),)
            and active.dtype == torch.bool, 'Expected one flag per Runner input')
    # Reuse the full registration-prefix and pointer checks, without removing any tokens.
    out = base.mask(state, board, actions, torch.zeros((len(state),1),dtype=torch.long))
    own = board[:,:,1] == 2
    require((board[:,:,0][own] > 0).all(), 'Already masked registration')
    out[:,:,0].masked_fill_(own & active[:,None], 0)
    return out


class Window(base.Audit):
    def __init__(self,jobs,sham):
        super().__init__(jobs,sham)
        self.sham = sham
        self.shadow = {}
        self.exposed = [Counter() for _ in jobs]
        self.when = [set() for _ in jobs]

    def choose(self, module, args, kwargs, output):
        """Arena memory always follows the open-list net on actual histories.

        Keep a second hidden state confined to each individual intervention
        turn. Only the selected logits replace the open policy's outputs.
        """
        state, board, actions = args
        ids, self.pending = self.pending, []
        require(len(ids) == len(state) == len(set(ids)) > 0 and (state[:,0] == 1).all()
                and set(kwargs) == {'hidden'}, 'Unexpected candidate routing')
        turns = []
        for i, (_,side,t,phase) in zip(ids,state[:,:4].tolist(),strict=True):
            require(self.jobs[i]['runner'] == 'net' and self.jobs[i]['corp'] in FIELD, 'Wrong side')
            apply = side == 1 and phase != 1 and t in TURNS[i % len(ARMS)]
            # Rehearse the same dual forward path in the intact pilot.
            turns.append(int(t) if apply else 0)
            self.exposure[i] += 1
            if apply:
                self.exposed[i][int(t)] += 1
                self.when[i].add(len(self.steps[i]))
        if not any(turns):
            return output
        active = torch.tensor(turns) > 0
        altered = anonymize(state,board,actions,active & (not self.sham))
        before = torch.stack([self.shadow.get((i,t),h)
                              for i,t,h in zip(ids,turns,kwargs['hidden'],strict=True)])
        logits, _, _, after = module.forward(state,altered,actions,hidden=before)
        if self.sham:
            require(torch.equal(logits,output[0]) and torch.equal(after,output[3]), 'Sham changed output')
        for i,t,h in zip(ids,turns,after,strict=True):
            if t:
                self.shadow[i,t] = h.clone()
        return (torch.where(active[:,None],logits,output[0]),*output[1:])


def collect(audit, games):
    jobs = audit.jobs
    require(len(games) == len(jobs) and len(jobs)%4 == 0, 'Missing game')
    rows = []
    for i,g in enumerate(games):
        arm = i%4
        start = i-arm
        phases = Counter(p for player,p,*_ in audit.steps[i] if player == 'net')
        require(g['i'] == i and g.get('winner') in base.SIDES and 'step_cap' not in g
                and 0 < g['steps'] <= LIMIT and 0 < phases.total() == audit.exposure[i]
                and _lineup(g,'dev') == _lineup(games[start],'dev'), 'Invalid matched game')
        # Every first divergence, even between the two masked arms, must be
        # a voluntary move inside exactly one of their intervention windows.
        for j in range(start,i):
            delta = base.difference(audit.steps[j],audit.steps[i])
            if delta is None:
                require(all(g[k] == games[j][k] for k in ('winner','steps','reason')), 'Unexplained outcome')
            else:
                require(not audit.sham and delta['at'] in audit.when[i] ^ audit.when[j]
                        and delta['turn'] in set(TURNS[arm]) ^ set(TURNS[j-start]), 'Outside intervention')
        if not arm:
            rows.append(dict(index=jobs[i]['index'],seat='runner',lineup=_lineup(g,'dev'),arms={}))
        rows[-1]['arms'][ARMS[arm]] = dict(winner=g['winner'],steps=g['steps'],phases=dict(phases),
                                           exposed=[audit.exposed[i][t] for t in (1,2)],
                                           first=base.difference(audit.steps[start],audit.steps[i]))
    return rows


@torch.inference_mode()
def play(spec, networks, pool, rival, start, width=WIDTH, sham=False):
    jobs = [dict(index=i,runner='net',corp=rival) for i in range(start,start+width) for _ in ARMS]
    config = dict(spec['config'],parallel=len(jobs))
    audit = Window(jobs,sham)
    execute = _bind(arena.play.__wrapped__,_decide=audit.decide)
    active = {k:net for k,net in networks.items() if k in ('net',rival)}
    torch.manual_seed(spec['seed'])
    with active['net'].register_forward_hook(audit.choose,with_kwargs=True):
        games, training = execute(config,jobs,active,sample=True,pool=pool)
    require(not training and not audit.pending, 'Unexpected training or leftover frames')
    return collect(audit,games)


def check(record, spec, keys, rival, start):
    b = record['batch']
    require(record['sha256'] == evidence(b) and b['spec'] == spec and b['rival'] == rival
            and b['start'] == start and b['seconds'] > 0 and len(b['rows']) == WIDTH,'Invalid batch')
    for i,row in enumerate(b['rows'],start):
        c,r,lists,names = row['lineup']
        ids = tuple(n.rsplit('-',1)[0] for n in names)
        require(row['index'] == i and row['seat'] == 'runner' and set(row['arms']) == set(ARMS)
                and (ids, ((c,r),tuple(lists))) == keys[i], 'Wrong registration')
        ref = row['arms']['open']
        for name,entry in row['arms'].items():
            arm = ARMS.index(name)
            p,first,counts = entry['phases'],entry['first'],entry['exposed']
            require(entry['winner'] in base.SIDES and 0 < entry['steps'] <= LIMIT
                    and set(p) <= set(base.PHASES) and all(type(n) == int and n > 0 for n in p.values())
                    and len(counts) == 2 and all(type(n) == int and n >= 0 and (t in TURNS[arm] or not n)
                                                 for t,n in enumerate(counts,1))
                    and sum(counts) <= sum(p.values()) <= entry['steps'] and sum(p.values()) > 0, 'Bad exposure')
            if first is None:
                require(all(entry[k] == ref[k] for k in ('winner','steps','phases')), 'Unexplained change')
            else:
                require(first['turn'] in TURNS[arm] and counts[first['turn']-1] > 0
                        and first['phase'] in ('first','later','other') and first['phase'] in p
                        and 0 <= first['at'] < min(entry['steps'],ref['steps']), 'Bad divergence')
    return b['rows']


read = _bind(base.read,check=check)
run = _bind(base.run,ROOT=ROOT,identity=identity,play=play,check=check,read=read)


def pilot(origin):
    spec = identity(origin,True)
    nets = base.load(origin,spec)
    with WorkerPool() as pool:
        for rival in FIELD:
            for sham in (True,False):
                rows = play(spec,nets,pool,rival,0,width=3,sham=sham)
                arms = [a for row in rows for a in row['arms'].values()]
                print(rival,'sham',sham,'games',len(arms),'exposures',
                      [sum(a['exposed'][t] for a in arms) for t in range(2)],
                      'changes',sum(a['first'] is not None for a in arms),flush=True)
    require(identity(origin,True) == spec,'Pilot changed')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--pilot',choices=ORIGINS)
    mode.add_argument('--lane',choices=('a','b'))
    args = cli.parse_args()
    base.cpu()
    if args.pilot:
        pilot(args.pilot)
    else:
        run(args.lane)
