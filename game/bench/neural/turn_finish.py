"""E1512. Complete the first newly legal event once and let self-play continue.

Use turn_finish.py --collect DRAW following turn_offer.py. Use --read
for the three-shuffle paired report. No optimization or hidden targets.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_offer as field
from turn_offer import ROOT, baseline, game, require, regular, save, study, wide
from turn_discovery import _bind, main_menu


class Complete:
    def __init__(self, choices, offers):
        self.original = choices
        self.offers = offers
        self.ticks = [0]*len(choices)
        self.drift = [0]*len(choices)
        self.interventions = [None]*len(choices)

    def choose(self, seats, rows, scores, sampled):
        actions = list(sampled)
        for j, ((i,side),row) in enumerate(zip(seats,rows,strict=True)):
            t = self.ticks[i]
            self.ticks[i] += 1
            at = self.offers[i]
            if self.interventions[i] is not None:
                continue
            # Reproduce the accepted prefix including all timing windows.
            # The normal sample has consumed the original seat's RNG draw.
            # Batch widths can change after some other game branches.
            original = self.original[i][t]
            self.drift[i] += int(actions[j] != original)
            actions[j] = original
            if at is None or t != at['index'] or original in at['actions']:
                continue
            options = at['actions']
            require(side == 'runner' and int(row[6])==at['turn'] and main_menu(row[4:52])
                    and row[1]>1 and all(0<=k<row[1] for k in options), 'Different event menu')
            a = max(options,key=lambda k:float(scores[j,k]))
            actions[j] = a
            self.interventions[i] = dict(index=t, original=original, selected=a,
                                         mass=float(np.exp(scores[j,options].astype(np.float64)).sum()))
        return actions

    def dispatch(self, seats, rows, *args):
        def sample(scores,keys,rng):
            require(keys==seats,'Expected one shared network')
            draws = game.batch._sample(scores,keys,rng)
            return self.choose(seats,rows,scores,draws)
        return _bind(game.batch.dispatch,_sample=sample)(seats,rows,*args)

    def play(self,bun,root,pairs,net,label):
        collect = torch.inference_mode()(_bind(game.batch.collect.__wrapped__,dispatch=self.dispatch))
        simulate = _bind(game.play,batch=SimpleNamespace(collect=collect),check_rules=wide.field.current)
        ends,choices,histories = simulate(bun,root,pairs,[(net,net)]*len(pairs),label=label,
                                          visits=baseline.Clock(pairs))
        del histories
        require(self.ticks==list(map(len,choices)),'Missing moves')
        return dict(choices=choices,ends=ends,drift=self.drift,interventions=self.interventions)


def score(control,offers,branch):
    events = field.changed(control,offers)
    total = []
    for i,(left,right,a,b,change,drift) in enumerate(zip(
            control['choices'],branch['choices'],control['ends'],branch['ends'],
            branch['interventions'],branch['drift'],strict=True)):
        require(a['deal']==b['deal']==i and a['winner'] in ('corp','runner')
                and b['winner'] in ('corp','runner') and type(drift) is int and drift>=0,
                'Wrong pair')
        if i in events:
            offer = offers[i]
            t = offer['index']
            require(change and change['index']==t and change['original']==left[t]
                    and left[:t]==right[:t] and right[t]==change['selected'] in offer['actions']
                    and 0<=change['mass']<=1.00001, 'Wrong first divergence')
        else:
            require(change is None and left==right and a==b,'Changed unexposed game')
        total.append([int(offers[i] is not None),int(i in events),int(a['winner']=='runner'),
                      int(b['winner']=='runner'),drift])
    require(len(total)==len(offers)==102,'Incomplete paired field')
    return total


def evaluate(bun,root,draw,read):
    label, tape, offers, proof = field.targets(bun,root,draw,True)
    path = ROOT/str(draw)/'finish.json'
    key = [proof,field.code('turn_finish.py')]
    if not path.exists():
        require(not read, 'Missing branch')
        net = study.restore(bun,root)
        actor = Complete(tape['choices'],offers)
        branch = actor.play(bun,root,tape['pairs'],net,label)
        score(tape,offers,branch)
        require(key==[field.targets(bun,root,draw,True)[3],field.code('turn_finish.py')],
                'Changed inputs')
        save(path,dict(key=key,branch=branch,digest=game.hash_json([key,branch])),exclusive=True)
    doc = json.loads(regular(path).read_bytes())
    branch = doc['branch']
    require(doc['key']==key and doc['digest']==game.hash_json([key,branch]), 'Changed result')
    rows = score(tape,offers,branch)
    print(draw,doc['digest'],np.sum(rows,axis=0).tolist(),flush=True)
    return rows


def summarize(rows):
    table = np.asarray(rows)
    require(table.shape==(3,102,5),'Wrong sample size')
    gains = table[:,:,3]-table[:,:,2]
    index = np.random.default_rng(1512).integers(0,102,size=(12000,102))
    boot = gains.mean(0)[index].mean(1)
    return dict(sums=table.sum(axis=(0,1)).tolist(),gained=int((gains>0).sum()),
                lost=int((gains<0).sum()),delta_pp=100*gains.mean(),
                paired95_pp=np.quantile(100*boot,[.025,.975]).tolist())


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--collect',action='store_true')
    mode.add_argument('--read',action='store_true')
    cli.add_argument('draw',nargs='?',type=int)
    args = cli.parse_args()
    if args.collect and args.draw in range(3):
        field.setup(args.draw,False,evaluate)
    elif args.read and args.draw is None:
        print(json.dumps(summarize([field.setup(i,True,evaluate) for i in range(3)]),allow_nan=False))
    else:
        cli.error('Use --collect DRAW or --read')
