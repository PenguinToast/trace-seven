"""E1255. Trace Runner policy and value sensitivities through actual GRU inputs.

Use CPU replay of E1168 with CUDA hidden. No optimizer, new deals, training
labels or development games. Report the path through recurrent memory only.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from plan_features import main_menu
import list_gradient as replay
import model
from turn_capture import source, BASE, PIN
from turn_stakes import save

GAMES = 108
HORIZON = 128
WIDTHS = (16, 32, 64, 128)


def spans(rows):
    """Last main choice of a multi-choice round, its start and previous start."""
    headers = np.stack([row[:52] for row in rows])
    require((headers[:,4] == 1).all() and np.all(headers[1:,6] >= headers[:-1,6])
            and (headers[:,1] > 0).all(), 'Invalid Runner clock')
    main = (headers[:,1] > 1) & main_menu(headers[:,4:52])
    turns = {}
    for i in np.flatnonzero(main).tolist():
        turns.setdefault(int(headers[i,6]),[]).append(i)
    return [(steps[-1],steps[0],turns.get(t-1, [None])[0])
            for t,steps in turns.items() if len(steps) >= 2]


def streams(net, histories):
    """Input, output and both direct derivatives at every recurrent step."""
    cache = []
    def detach(module, args, out):
        current = out[0].detach().requires_grad_()
        cache.append((args[0].detach(),current))
        return current,out[1]

    hook = net.history.register_forward_hook(detach)
    try:
        state = torch.zeros(len(histories),net.width)
        saved = [[] for _ in histories]
        for start in range(0,max(map(len,histories)),16):
            active = [j for j,tape in enumerate(histories) if len(tape)>start]
            parts = [histories[j][start:start+16] for j in active]
            rows = [row for part in parts for row in part+[part[-1]]*(16-len(part))]
            tensors = model.batch_rows(rows,net.device,net.spec)
            logits,value,_,final = net(*tensors, hidden=state[active], compute_belief=False)
            state[active] = final.detach()
            ((x,y),) = cache
            cache.clear()
            select = torch.tensor([int(row[2]) for row in rows])
            logp = logits.log_softmax(1)[torch.arange(len(rows)),select]
            require(logp.isfinite().all() and value.isfinite().all(), 'Invalid forward')
            # Downstream readouts have no cross-row edges. Detaching y isolates
            # each row's own derivative before backpropagating through the GRU.
            policy, = torch.autograd.grad(logp.sum(),y,retain_graph=True)
            critic, = torch.autograd.grad(value.sum(),y)
            for k,(j,part) in enumerate(zip(active,parts,strict=True)):
                saved[j].append(torch.stack([a[k,:len(part)] for a in (x,y.detach(),policy,critic)],1))
        return [torch.cat(tape) for tape in saved]
    finally:
        hook.remove()


def influence(gru, traces, roots, limit=HORIZON):
    """One independent prefix per root. Index zero is the last main decision."""
    starts = [max(0,end+1-limit) for j,end in roots]
    prefix = [traces[j][start:end+1] for start,(j,end) in zip(starts,roots,strict=True)]
    length = torch.tensor(list(map(len,prefix)))
    h0 = torch.stack([traces[j][start-1,1] if start else torch.zeros_like(traces[j][0,1])
                      for start,(j,end) in zip(starts,roots,strict=True)])
    batch = torch.nn.utils.rnn.pad_sequence(prefix,batch_first=True)
    x = batch[:,:,0].detach().requires_grad_()
    y,_ = gru(x,h0[None])
    idx = torch.arange(len(prefix)),length-1
    err = float((y[idx].detach()-batch[idx][:,1]).abs().max())
    require(err < 1e-4, 'Recurrent prefix diverged')
    slopes = []
    for side in (2,3):
        grad, = torch.autograd.grad(y[idx],x,batch[idx][:,side],retain_graph=side==2)
        energy = grad.double().square().sum(2)
        lag = length[:,None]-1-torch.arange(limit)[None,:]
        order = energy.gather(1,lag.clamp(min=0))
        slopes.append(order.masked_fill(lag<0,0))
    return torch.stack(slopes,1).numpy(),err


def describe(rows,energy):
    end,first,prev = np.array(rows,dtype=np.int64).T
    require((first < end).all() and ((prev == -1) | ((prev >= 0) & (prev < first))).all()
            and energy.shape == (len(rows),2,HORIZON) and np.isfinite(energy).all()
            and np.all(energy>=0), 'Invalid gradients or spans')
    result = {}
    for label,start in [('turn',first),('two',prev)]:
        eligible = start>=0
        require(eligible.any(), 'No eligible rounds')
        distance = end-start
        result[label] = dict(n=int(eligible.sum()), median=float(np.median(distance[eligible])),
            complete=[int(np.sum(eligible & (end//w==start//w))) for w in WIDTHS],
            possible=[int(np.sum(eligible & (distance < w))) for w in WIDTHS])
    lag = np.arange(HORIZON)[None,:]
    masks = {f'cut{w}':lag > end[:,None]%w for w in WIDTHS}
    masks.update(before_first=lag>(end-first)[:,None], lag16=lag>=16, lag32=lag>=32,
                 lag64=lag>=64, lag1=lag==1)
    for k,label in enumerate(('policy','value')):
        # Exclude lag zero entirely, including the path from current input to GRU.
        history = energy[:,k]* (lag>0)
        total = history.sum(1)
        valid = total>0
        require(valid.any(), 'No recurrent dependence')
        stats = result[label] = dict(nonzero=int(valid.sum()))
        for name,mask in masks.items():
            partial = (history*mask).sum(1)
            ratio = partial[valid]/total[valid]
            stats[name] = dict(pooled=float(partial.sum()/total.sum()),
                               median=float(np.median(ratio)),mean=float(ratio.mean()))
    return result


def run(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(),
            'Use CPU only')
    path = folder/'turn-gradient-e1255.json'
    require(not os.path.lexists(path), 'Existing result')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1255)
    started = perf_counter()
    code = [Path(__file__),Path(model.__file__),Path(replay.__file__),Path(sys.modules['plan_features'].__file__)]
    def digest():
        return {p.name:sha256(p.read_bytes()).hexdigest() for p in code}
    signature = digest()
    course,jobs,registration = source.inputs()
    records = source.metadata(course,jobs)
    prior = source.read(BASE,PIN)
    source.validate(records,registration,prior)
    parents = source._bind(replay.parents,cache=source.study)(course)
    replay.actor.pinned(source.EXE,source.ACTOR)
    results,all_rows,all_grads = [],[],[]
    for slot,(name,lane,_,_,work,moves,evidence) in enumerate(jobs):
        raw = parents[name,lane]
        state = torch.load(BytesIO(raw),map_location='cpu',weights_only=True)
        require(state['metadata']['teacher_free'] and state['schema']['profile'] == 'manual-compact-9-pass'
                and state['config'] == dict(width=192,depth=3,mechanics=True), 'Unexpected parent')
        net,_ = model.load(BytesIO(raw),state['schema'],torch.device('cpu'))
        net.requires_grad_(False).eval()
        tapes = replay.replay(source.EXE,work,moves,evidence,GAMES)
        require(len(tapes) == GAMES and all(sum(r[1]>1 for r in h) == prior[slot,j,:,source.COUNT].sum()
                                            for j,h in enumerate(tapes)), 'Changed tapes')
        tapes.sort(key=len)
        traces = []
        for i in range(0,len(tapes),24):
            traces.extend(streams(net,tapes[i:i+24]))
        require(all(len(t)==len(s) for t,s in zip(traces,tapes,strict=True)), 'Missing rows')
        roots,rows = [],[]
        for j,tape in enumerate(tapes):
            for end,first,prev in spans(tape):
                roots.append((j,end))
                rows.append((end,first,-1 if prev is None else prev))
        gradients,errs = zip(*(influence(net.history,traces,roots[i:i+96]) for i in range(0,len(roots),96)))
        energy = np.concatenate(gradients)
        stats = describe(rows,energy)
        results.append(dict(slot=slot,parent=records[slot]['parent'],max_error=max(errs),stats=stats))
        all_rows.extend(rows)
        all_grads.append(energy)
        print('Verified',slot,len(rows),max(errs),round(perf_counter()-started,1),flush=True)
        del tapes,traces
    replay.actor.pinned(source.EXE,source.ACTOR)
    require(signature==digest() and len(results)==4, 'Changed inputs')
    data = dict(players=results,total=describe(all_rows,np.concatenate(all_grads)),source=PIN,
                games=GAMES,code=signature,horizon=HORIZON,widths=WIDTHS)
    print('Published',save(path,data),flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    run(**vars(cli.parse_args()))
