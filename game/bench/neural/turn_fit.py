"""E1257. Change only the Runner's recurrent gradient boundaries.

Replay E1168 at CPU precision. In all arms advance the same 64-row
sequences. Let a Runner gradient travel within 16 rows, within a public
round, or through the entire 64-row block. Do not save tuned weights.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path
import random
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import click_fit as fit
from click_fit import source, BASE, PIN, learning, model, replay, seat, save
import turn_gradient

ARMS = ('short','round','long')
SIZE, BATCH, STEPS = 64,32,12


def boundaries(batch,arm):
    require(arm in ARMS, 'Unknown arm')
    cuts = torch.zeros(SIZE,len(batch),dtype=torch.bool)
    for j,(seq,start) in enumerate(batch):
        obs = seq.rows[start:start+SIZE]
        turns = [int(row[6]) for row in obs]
        require(start%SIZE == 0 and turns and turns==sorted(turns)
                and all(r[4]==obs[0][4] in (0,1) for r in obs), 'Invalid recurrent window')
        if arm=='short' or not obs[0][4]:
            cuts[16:len(obs):16,j] = True
        elif arm=='round':
            cuts[1:len(obs),j] = torch.tensor([x!=y for x,y in zip(turns,turns[1:])],dtype=torch.bool)
    return cuts


def recurrent(original,cuts,x,h):
    require(cuts.shape == (x.size(1),x.size(0)) and h.shape==(1,len(x),x.size(2)),
            'Unexpected GRU layout')
    ys = []
    for t in range(len(cuts)):
        h = torch.where(cuts[t][None,:,None],h.detach(),h)
        y,h = original(x[:,t:t+1],h)
        ys.append(y)
    return torch.cat(ys,dim=1),h


def train(net,opt,state,batches,arm):
    params = tuple(net.parameters())
    initial = seat.base.vector(params)
    opt.load_state_dict(deepcopy(state))
    history = net.history
    forward = history.forward
    cuts,norms,losses = [],[],[]
    try:
        for batch in batches:
            mask = boundaries(batch,arm)
            cuts.append(int(mask.sum()))
            with patch.object(history,'forward',lambda x,h:recurrent(forward,mask,x,h)):
                totals = learning.update(net,opt,batch,SIZE,True,False,.003,.2,
                                         beliefs=False,backward_only=True)
            losses.append(totals.tolist())
            norms.append(float(torch.nn.utils.clip_grad_norm_(params,1.,error_if_nonfinite=True)))
            opt.step()
        require(len(opt.state)==len(state['state']) and all(
            int(v['step'])==int(state['state'][k]['step'])+STEPS for k,v in opt.state_dict()['state'].items()),
            'Wrong optimizer count')
        return seat.base.vector(params)-initial,dict(norms=norms,losses=losses,cuts=cuts)
    finally:
        seat.copy_into(params,initial)
        opt.zero_grad(set_to_none=True)


@torch.no_grad()
def measure(net,tapes):
    """Advance each whole seat from zero again, including all singleton rows."""
    memory = torch.zeros(len(tapes),net.width)
    result = [[] for _ in tapes]
    for start in range(0,max(len(s.rows) for s in tapes),16):
        active = [j for j,s in enumerate(tapes) if start<len(s.rows)]
        parts = [tapes[j].rows[start:start+16] for j in active]
        rows = [r for p in parts for r in p+[p[-1]]*(16-len(p))]
        args = model.batch_rows(rows,net.device,net.spec)
        logits,values,_,h = net(*args,hidden=memory[active],compute_belief=False)
        memory[active] = h
        require(torch.equal(logits.isfinite(),args[2][...,1]!=0) and values.isfinite().all(),
                'Different legal support')
        logp = logits.double().log_softmax(1)
        for k,(j,part) in enumerate(zip(active,parts,strict=True)):
            idx = [16*k+i for i,row in enumerate(part) if row[1]>1]
            if idx:
                result[j].append((logp[idx],values[idx].double()))
    return result


def score(seq,old,new):
    ids = [i for i,r in enumerate(seq.rows) if r[1]>1]
    choice = torch.tensor([int(seq.rows[i][2]) for i in ids])
    residual = torch.tensor([[seq.advantages[i],seq.result-seq.behavior[i][1]]
                             for i in ids],dtype=torch.float64)
    data = []
    start = 0
    for (x,v),(y,w) in zip(old,new,strict=True):
        end = start+len(v)
        values = fit.exposure.score(x,y,choice[start:end],residual[start:end])
        # Signed terminal outcomes and network predictions give probabilities
        # after adding one and halving. Positive means lower Brier error.
        brier = ((seq.result-v).square()-(seq.result-w).square())/4
        data.append(torch.column_stack((values,brier)))
        start = end
    t = torch.cat(data).numpy()
    require(start==len(ids)>0 and t.shape==(start,4) and np.isfinite(t).all(), 'Missing held choices')
    result = dict(all=t.mean(0).tolist(),count=start)
    if seq.rows[0][4]:
        last = {i for i,_,_ in turn_gradient.spans(seq.rows)}
        use = [i in last for i in ids]
        require(sum(use)==len(last), 'Missing final menus')
        result.update(last=t[use].mean(0).tolist() if last else None,n=len(last))
    return result


def held_scores(net,seqs,held,deltas):
    params = tuple(net.parameters())
    initial = seat.base.vector(params)
    result = {arm:[] for arm in ARMS}
    try:
        for start in range(0,len(held),12):
            tapes = [seqs[2*j+k] for j in held[start:start+12] for k in (0,1)]
            before = measure(net,tapes)
            for arm in ARMS:
                seat.copy_into(params,initial+deltas[arm])
                after = measure(net,tapes)
                result[arm].extend(score(s,x,y) for s,x,y in zip(tapes,before,after,strict=True))
                seat.copy_into(params,initial)
        return result
    finally:
        seat.copy_into(params,initial)


def run(folder,slots):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and slots and len(set(slots))==len(slots),'Expected independent CPU work')
    out = {i:folder/f'turn-fit-e1257-{i}.json' for i in slots}
    require(all(not os.path.lexists(p) for p in out.values()),'Existing fit')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1257)
    start = perf_counter()
    course,jobs,registration = source.inputs()
    records = source.metadata(course,jobs)
    source.validate(records,registration,source.read(BASE,PIN))
    parents = source._bind(replay.parents,cache=source.study)(course)
    def digest():
        files = [Path(__file__),*[Path(m.__file__) for m in (learning,model,replay,fit,turn_gradient,
                                                             seat,seat.base,fit.exposure)]]
        return {p.name:sha256(p.read_bytes()).hexdigest() for p in files}
    code = digest()
    for i in slots:
        record = records[i]
        raw = parents[record['job'],record['lane']]
        state = torch.load(BytesIO(raw),map_location='cpu',weights_only=True)
        require(state['metadata']['teacher_free'] and state['schema']['profile']=='manual-compact-9-pass'
                and state['config']==dict(width=192,depth=3,mechanics=True),'Unexpected parent')
        net,_ = model.load(BytesIO(raw),state['schema'],torch.device('cpu'))
        saved = state['optimizer']
        group, = saved['param_groups']
        require(len(saved['state'])==100 and group['lr']==record['rate'],'Different optimizer')
        group.update(fused=False,foreach=False)
        opt = torch.optim.AdamW(net.parameters(),lr=group['lr'],fused=False,foreach=False)
        seqs,train_ids,held = fit.histories(i,jobs,net.eval())
        chunks = [(s,t) for j in train_ids for s in seqs[2*j:2*j+2] for t in range(0,len(s.rows),SIZE)]
        random.Random(125700+i).shuffle(chunks)
        require(len(chunks)>=BATCH*STEPS,'Insufficient training histories')
        batches = [chunks[j*BATCH:(j+1)*BATCH] for j in range(STEPS)]
        print(i,'replayed',len(chunks),round(perf_counter()-start,1),flush=True)
        deltas,diag = {},{}
        for arm in ARMS:
            deltas[arm],diag[arm] = train(net.train(),opt,saved,batches,arm)
            print(i,arm,round(perf_counter()-start,1),flush=True)
        require(all(d['losses'][0]==diag['short']['losses'][0] for d in diag.values()),
                'First forward pass changed')
        reference = deltas['short']
        report = dict(slot=i,parent=record['parent'],source=PIN,rate=group['lr'],code=code,
                      fit=train_ids,held=held,seed=125700+i,diagnostics=diag,steps=STEPS,size=SIZE,batch=BATCH,
                      relative={a:float((v-reference).norm()/reference.norm()) for a,v in deltas.items()},
                      scores=held_scores(net.eval(),seqs,held,deltas))
        require(code==digest(),'Changed model during fit')
        print(i,'verified',save(out[i],report),round(perf_counter()-start,1),flush=True)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('slots',type=int,nargs='+',choices=range(4))
    run(**vars(cli.parse_args()))
