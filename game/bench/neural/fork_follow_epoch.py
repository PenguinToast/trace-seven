"""E1477. Two CPU PPO passes with the same opening and three follow-up targets.

A full fixture pass takes one optimizer step. Only primary trajectories supply
ordinary training, the denominator and diagnostics. No weights are published.
"""
from copy import copy, deepcopy
import json
from pathlib import Path
from random import Random
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_epoch
import fork_follow_loss as suffix
import fork_update


MODES = ('opening','live','paired')


def prepare(mode, sequences, selected, branches):
    """Remove exactly the original live actor term on each targeted later row.

    Use the linearity of the clipped surrogate under positive scaling for the
    live contribution. Score the other line separately, with no critic terms.
    """
    require(mode in MODES and len(sequences) == 2*len(selected) > 0, 'Expected the paired fixture')
    local = list(sequences)
    roots,extras,changed = [],[],[]
    for i,((seq,k,pair,end),(p,a,b)) in enumerate(zip(selected,branches,strict=True)):
        require(seq is sequences[2*i+1] and k == a.root == b.root and p == pair.mass and 0 < p < 1
                and b.end == end and a.rows[k] is seq.rows[k] and b.rows[k][2] == pair.extra
                and seq.rows[k][2] == pair.live and b.behavior[k][0] == pair.old[1],
                'Misaligned training line')
        candidate = local[2*i+1] = copy(seq)
        candidate.advantages = seq.advantages.copy()
        roots.append((candidate,k,pair,end))
        extras.append((b,1.-p if mode == 'paired' else 0.))
        for j,delta in a.targets():
            require(seq.rows[j] is a.rows[j] and seq.behavior[j] is a.behavior[j], 'Other live trajectory')
            if mode != 'opening':
                candidate.advantages[j] = delta*(p if mode == 'paired' else 1.)
                changed.append((i,j))
    return local,roots,extras,changed


def accumulate(model,gradients,weight):
    for parameter in model.parameters():
        if parameter.grad is not None:
            if parameter not in gradients:
                gradients[parameter] = torch.zeros_like(parameter)
            gradients[parameter].add_(parameter.grad,alpha=weight)


def train(parent,prepared,mode):
    start = perf_counter()
    sequences,roots,extras,changed = prepared
    model = deepcopy(parent).requires_grad_(True).train()
    optimizer = torch.optim.AdamW(model.parameters(),lr=3e-6)
    staged = fork_update.stage(sequences,roots)
    update = fork_update.make_update(staged,'paired')
    blocks = [(seq,i) for seq in sequences for i in range(0,len(seq.rows),16)]
    active = sum(int(r[1] > 1) for seq in sequences for r in seq.rows)
    require(active > 0 and len(set(changed)) == len(changed), 'Missing live decisions')
    rng = Random(1477)
    metrics = []
    for epoch in range(2):
        rng.shuffle(blocks)
        gradients = {}
        totals = None
        seen = 0
        for start_at in range(0,len(blocks),24):
            part = blocks[start_at:start_at+24]
            seen += int(staged.host(part)[:,0].count_nonzero())
            result = update(model,optimizer,part,16,True,False,bonus=.003,kl_penalty=.2,
                            beliefs=False,backward_only=True,mechanics_weight=.2)
            require(result.isfinite().all() and result[0] > 0, 'Invalid PPO batch')
            totals = result if totals is None else totals+result
            accumulate(model,gradients,float(result[0])/active)
        require(int(totals[0]) == active and int(totals[3]) == len(staged.rows)
                and seen == len(roots), 'Wrong denominator or missing opening')
        # Evaluate every alternative on both comparison arms including zero
        # weights, so batch shapes and extra inference work remain matched.
        old_policy = float(totals[2])
        optimizer.zero_grad(set_to_none=True)
        terms,details = suffix.score(model,[line for line,_ in extras])
        weights = torch.tensor([w for _,w in extras])
        adjustment = -(weights*terms).sum()
        adjustment.backward()
        require(adjustment.isfinite() and (mode=='paired' or float(adjustment.detach())==0.),
                'Unexpected shadow contribution')
        accumulate(model,gradients,1./active)
        for p in model.parameters():
            p.grad = gradients.get(p)
        flat = torch.cat([p.grad.detach().flatten() for p in model.parameters() if p.grad is not None])
        if epoch == 0:
            initial = flat.clone(),torch.cat((totals[:2],totals[3:]))
        norm = torch.nn.utils.clip_grad_norm_(model.parameters(),1.,error_if_nonfinite=True)
        optimizer.step()
        metrics.append(dict(frames=int(totals[3]),voluntary=active,roots=seen,extra=details['moves'],
                            policy=(old_policy+float(adjustment.detach()))/active,changed=len(changed),
                            norm=float(norm),kl=float(totals[6])/active,clip=float(totals[7])/active))
        require(all(p.isfinite().all() for p in model.parameters()),'Nonfinite policy')
    result = dict(epochs=metrics, digest=fork_epoch.digest(model))
    print('Checked',mode,round(perf_counter()-start,1),result['digest'],flush=True)
    return result,initial


def run():
    parent,seqs,roots,branches = suffix.study.capture()
    original = fork_epoch.digest(parent)
    before = [(s.returns.copy(),s.advantages.copy()) for s in seqs]
    output,first = {},{}
    for mode in MODES:
        inputs = prepare(mode,seqs,roots,branches)
        output[mode],first[mode] = train(parent,inputs,mode)
        require(all(np.array_equal(s.returns,r) and np.array_equal(s.advantages,a)
                    for s,(r,a) in zip(seqs,before,strict=True)), 'Mutated rollout')
    require(all(torch.equal(first[m][1],first['opening'][1]) for m in MODES)
            and len({d['digest'] for d in output.values()}) == 3 and fork_epoch.digest(parent) == original,
            'Non-actor totals changed, identical arms or parent mutation')
    for a,b in (('opening','live'),('opening','paired'),('live','paired')):
        left,right = first[a][0],first[b][0]
        change = float((right-left).norm()/left.norm())
        require(np.isfinite(change) and change > 0,'Ineffective branch')
        output[b+'_vs_'+a] = change
    return output


if __name__ == '__main__':
    print(json.dumps(run(),sort_keys=True,allow_nan=False))
