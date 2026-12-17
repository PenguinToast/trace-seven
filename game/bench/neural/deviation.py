"""Paired Runner interventions under frozen same-lineage policies. No PPO data."""
import argparse
from contextlib import contextmanager
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import random
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from wire import words
from workers import WorkerPool, rollout

SCOPES = ('install', 'break', 'commit')
FIELDS = ['intercept','corp_credits','corp_needed','credits','clicks','needed','grip','tags',
          'ice','rezzed','advanced','stopped','known_agenda','known_asset','active_breakers',
          'live_ends','live_subs','strength','quoted_price','cards','counters']


def intervention(row, sampled, scope, breakers, rng):
    """Choose once using only this Runner menu, before seeing the outcome.

    The alternate draw does not advance either seat's sampling stream.
    """
    if row[4] != 1 or row[1] < 2:
        return
    s = row[4:52]
    if scope == 'break':
        if s[24] != 10:
            return
    elif s[1] != 1 or s[3] != 2 or s[24]:
        return
    n, m = map(int, row[:2])
    middle = 52 + 32*n
    b = row[52:middle].reshape(n,32)
    a = row[middle:middle+36*m].reshape(m,36)
    if row[2] != -1 or row[3] or np.any(row[-n:] != -1):
        raise ValueError('Expected unlabelled acting observation')
    ice = np.zeros(32,dtype=int)
    if scope == 'break':
        # An explicit end-the-run subroutine in the quote, or a plan
        # covering every live subroutine on the encountered ice.
        live = np.flatnonzero((b[:,1] == 15) & (b[:,16] == 1) & (b[:,14] > 0))
        if len(live) != 1:
            return
        ice = b[live[0]]
        if not ice[21]:
            return
        target = b[ice[21]-1]
        pro = np.flatnonzero((a[:,3] == live[0]+1) & (a[:,8] > 0)
                            & ((a[:,21] > 0) | (a[:,8] >= ice[13])))
        con = np.flatnonzero(a[:,1] == 12)
    else:
        pro = [j for j in np.flatnonzero((a[:,1] == 3) & (a[:,3] > 0))
               if (t := b[a[j,3]-1])[1] == 14 and t[13] and t[5] > 0 and t[7] > 0]
        if not pro:
            return
        if scope == 'install':
            con = [j for j in np.flatnonzero((a[:,1] == 4) & (a[:,2] > 0))
                   if b[a[j,2]-1,1] == 6 and a[j,0] in breakers]
        else:
            # If the learner chose this run, substitute one legal basic
            # economy action. Otherwise draw an eligible run against it.
            con = [j for j in range(m) if j not in pro and (sampled not in pro or a[j,1] in (1,2))]
    if not len(pro) or not len(con) or (sampled not in pro and sampled not in con):
        return
    forward = sampled in con
    alternative = int(rng.choice(pro if forward else con))
    action = a[alternative if forward else sampled]
    if scope != 'break':
        target = b[action[3]-1]
    equipped = sum(1 for p in b if p[0] in breakers and not (p[19] & 2)
                   and (p[1] == 13 or (p[1] == 17 and p[26] == 1)))
    x = [1, *s[[5,8,13,14,16,18,20]], *target[[5,8,7,18,22,24]], equipped,
         *ice[[14,13,12]], *action[[5,31,33]]]
    return dict(choice=int(sampled), alternate=alternative, forward=bool(forward),
                turn=int(s[2]), x=list(map(int, x)))


class Twins:
    def __init__(self, driver, jobs, seed, scope, breakers):
        self.driver, self.remaining = driver, driver.remaining
        self.jobs, self.seed, self.scope, self.breakers = jobs, seed, scope, breakers
        self.pending, self.events = {}, {}
        self.hashes = [hashlib.sha256() for _ in jobs]

    def receive(self, w):
        value = self.driver.receive(w)
        if value['batch']:
            self.pending[w] = value['batch']
        return value

    def send(self, w, answers):
        batch = self.pending.pop(w)
        reply = list(answers)
        positions = {item['i']:j for j,item in enumerate(batch)}
        for item, move in zip(batch, answers, strict=True):
            i = item['i']
            pair = i//2
            if pair in self.events:
                continue
            if (i ^ 1) not in positions:
                raise ValueError('Twins must share one batch until intervention')
            data = item['row']
            h = self.hashes[i]
            h.update(len(data).to_bytes(4,'little'))
            h.update(data)
            h.update(int(move).to_bytes(4,'little'))
        for j,item in enumerate(batch):
            i = item['i']
            if i%2 or i//2 in self.events:
                continue
            if self.hashes[i].digest() != self.hashes[i+1].digest():
                raise ValueError('Divergent pre-intervention observations or actions')
            if item['side'] != 'runner':
                continue
            deal = self.jobs[i]['index']
            row = words(item['row'])
            if len(row) < 52 or row[1] == 1:
                continue
            proposal = intervention(row, answers[j], self.scope, self.breakers,
                                    random.Random(f'{self.seed}/{deal}/{self.scope}'))
            if proposal:
                reply[positions[i+1]] = proposal['alternate']
                self.events[i//2] = dict(proposal, prefix=self.hashes[i].hexdigest())
        self.driver.send(w, reply)

    def results(self, games):
        for i in range(0, len(games), 2):
            original, altered = games[i:i+2]
            event = self.events.get(i//2)
            if not original.get('winner') or not altered.get('winner'):
                raise ValueError('Incomplete twin deal')
            if not event and (original['winner'],original['steps']) != (altered['winner'],altered['steps']):
                raise ValueError('Unchanged deal diverged')
            yield dict(index=self.jobs[i]['index'], original=original['winner']=='runner',
                       altered=altered['winner']=='runner', event=event)


def collect(args):
    import torch
    from arena import play
    from model import CATALOG, schema, load
    if args.out.exists() or not args.deals or args.deals.startswith('confirm'):
        raise ValueError('Expected a new development output and seed prefix')
    if args.parallel % args.workers or args.pairs % args.parallel:
        raise ValueError('Use whole batches with equal pair counts per worker')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(args.seed)
    spec = schema(2, args.runtime)
    nets, parents = {}, {}
    for pilot, path in [('net', args.checkpoint), ('past', args.past)]:
        model, state = load(path, spec, args.device)
        nets[pilot] = model
        meta = state['metadata']
        parents[pilot] = dict(teacher_free=meta.get('teacher_free'), games=meta['games'],
                             sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    lane = parents['net']['teacher_free']
    if (type(lane) is not bool or parents['past']['teacher_free'] is not lane
            or parents['net']['games'] <= parents['past']['games']):
        raise ValueError('Expected an earlier opponent with the same ancestry')
    catalog = {p['id'] for p in json.loads(CATALOG.read_bytes()) if 'icebreaker' in p['subtypes']}
    breakers = {i for i,name in enumerate(spec['cardIds'],1) if name in catalog}
    config = dict(pool='varied', seed=args.deals, workers=args.workers, parallel=2*args.parallel,
                  runtime=args.runtime, binary=True, headless=True, selective=True,
                  maxSteps=6000, version=2, deterministic=True)
    output = {}
    with WorkerPool() as pool:
        for scope in args.scopes:
            data = []
            for start in range(0, args.pairs, args.parallel):
                jobs = [dict(index=i, corp='past', runner='net') for i in range(start,start+args.parallel)
                        for _ in range(2)]
                @contextmanager
                def simulator(*params):
                    nonlocal twins
                    with rollout(*params) as driver:
                        twins = Twins(driver, jobs, args.deals, scope, breakers)
                        yield twins
                twins = None
                games, paths = play(config, jobs, nets, sample=True, record=False, pool=pool, simulator=simulator)
                if paths:
                    raise ValueError('Interventions cannot generate PPO trajectories')
                data.extend(twins.results(games))
                print(scope, len(data), dict(Counter('none' if not r['event'] else
                      'forward' if r['event']['forward'] else 'reverse' for r in data)), flush=True)
            output[scope] = data
    result = dict(config=config, parents=parents, seed=args.seed, fields=FIELDS, pairs=args.pairs,
                  script=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(), encoder=spec['encoder'],
                  device=args.device, torch=str(torch.__version__), scopes=output)
    with args.out.open('x',encoding='utf8') as f:
        json.dump(result,f)
    return result

def contrast(data):
    """Learn from the first half only, with a fixed penalty and no model selection.

    Regress the forward change in win probability. An observed reverse swap
    gets the opposite sign. Keep unchanged and tied games in the denominator.
    """
    cut = len(data)//2
    train = [r for r in data[:cut] if r['event']]
    delta = lambda r: int(r['altered']) - int(r['original'])
    sign = lambda r: 1 if r['event']['forward'] else -1
    selected = [r for r in data if r['event']]
    summary = dict(pairs=len(data), eligible=len(selected), training=len(train),
                   forward=sum(sign(r)>0 for r in selected),
                   flip_wins=sum(delta(r)>0 for r in selected), flip_losses=sum(delta(r)<0 for r in selected))
    if len(train) < 32 or len(data)-cut < 32:
        return summary
    x = np.array([r['event']['x'] for r in train],dtype=np.float64)
    y = np.array([delta(r)*sign(r) for r in train])
    mu, scale = x.mean(0), x.std(0).clip(min=1.)
    mu[0] = 0
    z = (x-mu)/scale
    beta = np.linalg.solve(z.T@z + np.eye(len(FIELDS))*16, z.T@y)
    gains = []
    switched = 0
    for r in data[cut:]:
        g = 0
        if r['event'] and sign(r)*((np.asarray(r['event']['x'])-mu)/scale @ beta) > 0:
            g = delta(r)
            switched += 1
        gains.append(g)
    summary.update(test=len(gains), switched=switched, wins=gains.count(1), losses=gains.count(-1),
                   pp=round(100*np.mean(gains),2))
    # With almost no discordant pairs resampling often produces a point
    # mass at zero. Suppress those intervals rather than imply precision.
    if gains.count(1)+gains.count(-1) >= 12:
        rng = np.random.default_rng(8128)
        changes = rng.multinomial(len(gains), np.bincount(np.asarray(gains)+1, minlength=3)/len(gains), 10000)
        summary['interval'] = np.round(np.quantile(100*(changes[:,2]-changes[:,0])/len(gains),
                                                    [.025,.975]), 2).tolist()
    return summary


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('checkpoint', type=Path)
    p.add_argument('past', type=Path)
    p.add_argument('out', type=Path)
    p.add_argument('--scopes', choices=SCOPES, nargs='+', default=list(SCOPES))
    p.add_argument('--pairs', type=positive, default=1024)
    p.add_argument('--parallel', type=positive, default=128, help='Pairs in flight, each using two game slots')
    p.add_argument('--workers', type=positive, default=8)
    p.add_argument('--runtime', default='node')
    p.add_argument('--device', default='cpu', choices=('cpu','cuda'))
    p.add_argument('--deals', default='one-change-a')
    p.add_argument('--seed', type=int, default=717)
    args = p.parse_args()
    for key, data in collect(args)['scopes'].items():
        print(key, json.dumps(contrast(data)))
