"""E1476. Recurrent PPO actor scores along each verified two-round line.

Run fork_follow_loss.py in the E1475 environment. Isolated CPU rehearsal
only. Never step the optimizer or change the live training objective.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_followthrough as study
from model import batch_rows


def blend(mass,live,extra):
    """Stratum probabilities multiply sums of per-action scores, including empty sums."""
    require(0 < mass < 1, 'Invalid opening weight')
    return mass*live+(1-mass)*extra


def surrogate(logp, old, advantages):
    """Clip each move relative to its own frozen behavior, before combining lines."""
    require(logp.shape == old.shape == advantages.shape and not old.requires_grad
            and not advantages.requires_grad, 'Inconsistent or trainable label')
    r = (logp-old).exp()
    return torch.minimum(r*advantages,r.clamp(.8,1.2)*advantages)


def blocks(line):
    # A block boundary in the original primary trajectory remains a
    # boundary on its alternative. Pre-root rows can provide context.
    targets = dict(line.targets())
    by_block = {}
    for j in targets:
        by_block.setdefault(j//16*16,[]).append(j)
    return [(offset,[(j-offset,targets[j]) for j in js]) for offset,js in by_block.items()]


def score(net,lines):
    """Sum by line, with fixed zero for an immediate ending. Exclude openings."""
    rows,hidden,positions,selected,old,advantages,owner,values = [],[],[],[],[],[],[],[]
    for i,line in enumerate(lines):
        for start,items in blocks(line):
            hidden.append(line.behavior[start][2])
            part = line.rows[start:start+16]
            for index,delta in items:
                positions.append(len(rows)+index)
                owner.append(i)
                selected.append(int(part[index][2]))
                old.append(line.behavior[start+index][0])
                values.append(line.behavior[start+index][1])
                advantages.append(delta)
            rows.extend(part+[part[-1]]*(16-len(part)))
    if not rows:
        return net.policy[-1].weight.sum().expand(len(lines))*0,dict(blocks=0,moves=0,value=0.,logp=0.)
    inputs = batch_rows(rows,net.device,net.spec)
    before = torch.as_tensor(np.stack(hidden),device=net.device)
    logits,v,_,_ = net(*inputs,hidden=before,compute_belief=False)
    logp = logits[positions].log_softmax(1).gather(1,torch.tensor(selected)[:,None]).flatten()
    targets = torch.tensor(old,dtype=torch.float32)
    drift = float((logp.detach()-targets).abs().max())
    error = float((v.detach()[positions]-torch.tensor(values)).abs().max())
    require(torch.isfinite(logp).all() and np.isfinite(error), 'Invalid recurrent output')
    terms = surrogate(logp,targets,torch.tensor(advantages,dtype=torch.float32))
    total = terms.new_zeros(len(lines)).index_add(0,torch.tensor(owner),terms)
    return total,dict(blocks=len(hidden),moves=len(selected),value=error,logp=drift)


def gradient(net,objective,retain=False):
    params = tuple(net.parameters())
    grads = torch.autograd.grad(objective,params,allow_unused=True,retain_graph=retain)
    require(all(g is None or torch.isfinite(g).all() for g in grads), 'Nonfinite gradient')
    return torch.cat([(torch.zeros_like(p) if g is None else g).flatten()
                      for p,g in zip(params,grads,strict=True)])


def moments(mass,x,y):
    """Exact second moments under random selection conditional on a pair."""
    z = blend(mass,x,y)
    single = blend(mass,x.square().sum(),y.square().sum())
    paired = z.square().sum()
    removed = mass*(1-mass)*(x-y).square().sum()
    torch.testing.assert_close(single,paired+removed,rtol=1e-5,atol=1e-8)
    return [float(single),float(paired),float(removed)]


def inspect(net,branches):
    require(net.device.type == 'cpu' and len(branches) > 0, 'CPU sample required')
    net.requires_grad_(True).train()
    original = study.fork_grouped.epoch.digest(net)
    stats,records = [],[]
    for mass,live,extra in branches:
        terms,meta = score(net,[live,extra])
        x = gradient(net,terms[0],retain=True)
        y = gradient(net,terms[1])
        stats.append(moments(mass,x,y))
        records.append(meta)
    # Compare a single joint backward pass with separately recomputed
    # lines. Exercise both the policy and sequence model, with no critic.
    lines = [line for _,a,b in branches for line in (a,b)]
    weights = torch.tensor([w for mass,_,_ in branches for w in (mass,1.-mass)])
    terms,meta = score(net,lines)
    together = gradient(net,(weights*terms).sum(),retain=True)
    played = gradient(net,terms[::2].sum())
    reference = torch.zeros_like(together)
    individual = []
    for w,line in zip(weights,lines,strict=True):
        term,info = score(net,[line])
        individual.append(info)
        reference += w*gradient(net,term[0])
    discrepancy = float((reference-together).norm()/together.norm())
    drift = {k:max(m[k] for m in [*records,meta,*individual]) for k in ('logp','value')}
    require(meta['moves'] == sum(m['moves'] for m in records) == sum(m['moves'] for m in individual)
            and max(drift.values()) < .001 and discrepancy < .001
            and study.fork_grouped.epoch.digest(net) == original, 'Recurrent or weighted gradient mismatch')
    x,y,z = np.sum(stats,axis=0)
    return dict(roots=len(branches), digest=sha256(json.dumps(study.counts(branches),sort_keys=True).encode()).hexdigest(),
                grouped=meta, maximum_drift=drift, relative_gradient_error=discrepancy,
                live_norm=float(played.norm()), paired_norm=float(together.norm()),
                relative_change=float((played-together).norm()/played.norm()),
                dot_cosine=float(torch.nn.functional.cosine_similarity(played,together,dim=0)),
                single_moment=x,paired_moment=y,removed=z,share=z/x,
                by_pair=stats)


if __name__ == '__main__':
    model,_,_,pairs = study.capture()
    print(json.dumps(inspect(model,pairs),sort_keys=True,allow_nan=False))
