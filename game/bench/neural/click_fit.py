"""E1252. Does a policy change improve the value of playing two clicks together?

CPU replay from the E1168 Scratch inputs. Fit 12 sequential AdamW steps on
mixed seats. Compare on unseen registrations, never on development games.
All updated weights are private to one process.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import random
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_pairs as joint
from dual_report import require
import exposure_transfer as exposure
import list_gradient as replay
import learning
import model
import transfer_step
from turn_capture import source, BASE, PIN
from turn_stakes import save

seat = exposure.seat
GAMES, WIDTH, STEPS = 108, 128, 12
ARMS = ('ordinary','paired','shuffle')


def split(pairs):
    def deck(d):
        return d['side'], d['identity'], tuple(sorted(d['cards'].items()))
    held = list(range(0,GAMES,3))
    locked = {deck(d) for i in held for d in pairs[i]}
    fit = [i for i in range(GAMES) if i%3 and not any(deck(d) in locked for d in pairs[i])]
    require(len(fit) >= 60 and len(held) == 36, 'Unexpected registration overlap')
    return fit, held


def histories(slot, jobs, net):
    _,_,_,_,work,moves,evidence = jobs[slot]
    fit, held = split(json.loads(work)['pairs'])
    replay.actor.pinned(source.EXE,source.ACTOR)
    pairs = replay.replay(source.EXE,work,moves,evidence,GAMES,both=True)
    replay.actor.pinned(source.EXE,source.ACTOR)
    sequences = []
    for i,pair in enumerate(pairs):
        require(evidence[i]['winner'] in ('corp','runner'), 'Nonterminal tape')
        for k,rows in enumerate(pair):
            sign = 1 if evidence[i]['winner'] == ('corp','runner')[k] else -1
            rows[-1][3] = sign
            sequences.append(learning.Sequence(rows,sign,[]))
    for i in range(0,len(sequences),24):
        group = sequences[i:i+24]
        seat.base.reconstruct(net, [s.rows for s in group], model, group, None, old=False)
        for seq in group:
            learning.credit(seq,.8,.95)
    return sequences, fit, held


def blocks(seqs, indices):
    return [(s,i) for j in indices for s in seqs[2*j:2*j+2] for i in range(0,len(s.rows),16)]


def count_edges(seqs,indices):
    within = total = 0
    for i in indices:
        seq = seqs[2*i+1]
        for a,b in joint.pairs([(seq,0)],length=len(seq.rows)):
            total += 1
            within += int(a//16 == b//16)
    return dict(total=total,in_block=within)


def train(net, optimizer, state, batches, arm, seed):
    params = tuple(net.parameters())
    initial = seat.base.vector(params)
    optimizer.load_state_dict(deepcopy(state))
    statistics = []
    try:
        for i,b in enumerate(batches):
            stats = {}
            edges = joint.pairs(b)
            require(len(edges) >= 3, 'Insufficient pair coverage')
            if arm == 'shuffle':
                edges = joint.shuffle(edges,seed+i)
            handle = None if arm == 'ordinary' else joint.hook(b,edges,stats)
            seat.measure(net,optimizer,b,learning,handle)
            require(arm == 'ordinary' or stats['pairs'] == len(edges), 'Missing interaction derivative')
            norm = torch.nn.utils.clip_grad_norm_(params,1.,error_if_nonfinite=True)
            optimizer.step()
            statistics.append(dict(stats,norm=float(norm)))
        require(len(optimizer.state) == len(state['state']) and
                all(int(x['step']) == int(state['state'][k]['step'])+len(batches)
                    for k,x in optimizer.state_dict()['state'].items()), 'Lost AdamW history')
        return seat.base.vector(params)-initial,statistics
    finally:
        seat.copy_into(params,initial)
        optimizer.zero_grad(set_to_none=True)


def aggregate(batch, original, candidate, games, table):
    # Evaluate exact menu divergence and unclipped changes in logged likelihood.
    # Report ordinary per-choice gain and the extra adjacent product separately.
    pos, choice, residual, ids = exposure.targets(batch)
    require(len(original) == len(candidate) == len(pos), 'Incomplete check probabilities')
    values = exposure.score(original,candidate,choice,residual)
    diff = (candidate-original).gather(1,choice[:,None]).expm1().flatten()
    index = {int(k):i for i,k in enumerate(pos)}
    correction = torch.zeros_like(residual)
    for a,b in joint.pairs(batch):
        x,y = index[a],index[b]
        require(ids[x] == ids[y], 'Cross-game advantage')
        correction[y] = diff[x]*diff[y]*residual[y]
    data = torch.cat((torch.ones((len(ids),1)),values,correction),1).numpy()
    require(np.isfinite(data).all(), 'Nonfinite held metric')
    np.add.at(table,[games[i] for i in ids],data)


def compare(net, seqs, held, changes):
    ids = {id(seqs[2*i+s]):2*j+s for j,i in enumerate(held) for s in (0,1)}
    rows = blocks(seqs,held)
    batches = [rows[i:i+WIDTH] for i in range(0,len(rows),WIDTH)]
    before = exposure.evaluate(net,learning,batches,torch.zeros_like(changes['ordinary']))

    def evaluate(delta):
        after = exposure.evaluate(net,learning,batches,delta)
        table = np.zeros((2*len(held),6))
        for b,x,y in zip(batches,before,after,strict=True):
            aggregate(b,x,y,ids,table)
        require((table[:,0] > 0).all(), 'Missing seat metrics')
        return table

    base = evaluate(changes['ordinary'])
    def kl(t):
        return float(t[:,3].sum()/t[:,0].sum())
    target = kl(base)
    require(target > 0, 'Missing policy change')
    result = dict(ordinary=dict(raw=base.tolist(),matched=base.tolist(),scale=1.))
    for arm in ARMS[1:]:
        # Match full-menu KL only, without fitting to any outcome.
        def measure(scale):
            t = evaluate(changes[arm]*scale)
            return np.column_stack((t[:,:2],np.full(len(t),kl(t)),t[:,2:]))
        raw,adjusted,scale = transfer_step.match(measure,target)
        result[arm] = dict(raw=np.delete(raw,2,axis=1).tolist(),
                           matched=np.delete(adjusted,2,axis=1).tolist(),scale=scale)
    return result


def run(folder, slots):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and len(set(slots)) == len(slots) and slots, 'Independent CPU arms required')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1252)
    started = perf_counter()
    out = {i:folder/f'click-fit-e1252-{i}.json' for i in slots}
    require(all(not os.path.lexists(path) for path in out.values()), 'Existing study')
    course,jobs,registration = source.inputs()
    records = source.metadata(course,jobs)
    source.validate(records,registration,source.read(BASE,PIN))
    parents = source._bind(replay.parents,cache=source.study)(course)
    print('Verified training cohort',slots,flush=True)
    files = [Path(m.__file__) for m in (joint,seat,seat.base,learning,model,exposure,transfer_step,replay)]
    files.append(Path(__file__))
    def digest():
        return {f.name:sha256(f.read_bytes()).hexdigest() for f in files}
    code = digest()
    for slot in slots:
        record = records[slot]
        raw = parents[record['job'],record['lane']]
        saved = torch.load(BytesIO(raw),map_location='cpu',weights_only=True)
        require(saved['metadata']['teacher_free'] and saved['schema']['profile'] == 'manual-compact-9-pass'
                and saved['config'] == dict(width=192,depth=3,mechanics=True), 'Unexpected source weights')
        net,_ = model.load(BytesIO(raw),saved['schema'],torch.device('cpu'))
        state = saved['optimizer']
        group, = state['param_groups']
        require(group['lr'] == record['rate'] and len(state['state']) == 100, 'Different optimizer')
        group.update(fused=False, foreach=False)
        optimizer = torch.optim.AdamW(net.parameters(),lr=group['lr'],fused=False,foreach=False)
        seqs,fit,held = histories(slot,jobs,net.eval())
        seed = 125200+slot
        chunks = blocks(seqs,fit)
        random.Random(seed).shuffle(chunks)
        require(len(chunks) >= STEPS*WIDTH and len(held) == 36, 'Insufficient training sample')
        batches = [chunks[i*WIDTH:(i+1)*WIDTH] for i in range(STEPS)]
        data = dict(slot=slot, parent=record['parent'], deal=record['deal'], seed=seed,
                    source=PIN, code=code, fit=fit, held=held, coverage=count_edges(seqs,fit),
                    settings=dict(length=16, batch=WIDTH, steps=STEPS, rate=group['lr'], kl=.2, entropy=.003))
        print(slot,'replayed',len(fit),len(held),data['coverage'],round(perf_counter()-started,1),flush=True)
        changes, diagnostics = {}, {}
        for arm in ARMS:
            changes[arm],diagnostics[arm] = train(net.train(),optimizer,state,batches,arm,seed)
            print(slot,arm,'steps',len(diagnostics[arm]),round(perf_counter()-started,1),flush=True)
        base = changes['ordinary']
        data.update(diagnostics=diagnostics,
                    relative={a:float((d-base).norm()/base.norm()) for a,d in changes.items()},
                    results=compare(net.eval(),seqs,held,changes))
        require(code == digest(), 'Changed learner during study')
        print(slot,'verified',save(out[slot],data),round(perf_counter()-started,1),flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('slots',type=int,nargs='+',choices=range(4))
    run(**vars(cli.parse_args()))
