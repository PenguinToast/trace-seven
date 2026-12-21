"""E1140. Check grouped PPO readout gradients using real Scratch histories on CPU.

The two first E1131 deal prefixes use the recorded choices, fresh FP32
behavior, real hidden vectors, returns and step targets. No optimizer step.
"""
from contextlib import nullcontext
from functools import partial
import json
import os
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from menu_bands import Packed
from menu_widths import EXE, LIBRARY, ROOT, encoder, trial, require, stage

BANDS = {
    (144, 48, 160, 16): ((608, 4), (256, 11), (160, 16)),
    (192, 64, 320, 16): ((480, 3), (320, 10), (224, 16)),
    (208, 96, 320, 24): ((480, 4), (320, 17), (224, 24)),
}


def evaluate(net, opt, cfg, batch, blocks, packed):
    observed = {}

    def forward(*args, **kwargs):
        logits, value, label, memory, changes = out = batch.forward(net, *args, **kwargs)
        require(label is None, 'Unexpected belief supervision')
        observed.update(logits=logits.detach(), memory=memory.detach(), value=value.detach(),
                        changes=changes.detach())
        return out

    indices = torch.as_tensor(trial.learning.CHANGES)
    alternative = (patch.object(net.readout, 'forward', partial(packed.apply, net.readout))
                   if packed else nullcontext())
    with patch.object(net, 'forward', forward), alternative:
        observed['metrics'] = trial.ppo_graph.compute(net, opt, batch, blocks, cfg, indices).detach()
    grad = {name: p.grad.clone() for name, p in net.named_parameters() if p.grad is not None}
    require(len(grad) == 100 and all(not key.startswith('belief.') for key in grad), 'Wrong parameters')
    opt.zero_grad(set_to_none=True)
    return observed, grad


def compare(net, opt, cfg, layout, key, indexed, chosen):
    ids = torch.tensor(chosen, dtype=torch.long)
    batch = encoder.Batch(layout, ids, key)
    blocks = [indexed[i] for i in chosen]
    c = layout.cache
    widths = c.info[c.rows[ids], 3].flatten()
    route = Packed.prepare(widths.numpy(), BANDS[key], net.device)
    require(route is not None, 'Rehearsal overflows band capacity')
    dense, g = evaluate(net, opt, cfg, batch, blocks, None)
    test, h = evaluate(net, opt, cfg, batch, blocks, route)
    require(g.keys() == h.keys(), 'Changed gradient coverage')
    legal = torch.arange(key[-1]) < widths[:, None]
    for out in (dense, test):
        require(torch.equal(out['logits'].isfinite(), legal)
                and torch.isneginf(out['logits'][~legal]).all(), 'Missing move or exposed padding')
        out['logits'] = out['logits'][legal]
        require(all(torch.isfinite(t).all() for t in out.values()), 'Nonfinite model output')
    for name in dense:
        torch.testing.assert_close(dense[name], test[name], rtol=3.e-5, atol=2.e-5)
    for name in g:
        torch.testing.assert_close(g[name], h[name], rtol=1.e-3, atol=3.e-6)
    x, y = [torch.cat([v.flatten() for v in table.values()]).double() for table in (g, h)]
    return dict(shape=key, singleton=int((widths == 1).sum()), live=int(widths.sum()),
                short=int((~c.valid[ids]).sum()), max_delta={
                    k: (dense[k]-test[k]).abs().max().item() for k in dense},
                max_grad=(x-y).abs().max().item(), relative_grad=((x-y).norm()/x.norm()).item())


def verify(job):
    item = next(trial.inputs(ROOT/job, job))
    cfg = SimpleNamespace(**item[1])
    cfg.device, cfg.bf16, cfg.queued_ppo = 'cpu', False, True
    parent = item[0]['log'][-1]['warm_rate']['parent']
    path = Path('.neural/sweep-field-e1100/weights')/(parent['checkpoint']+'.pt')
    net, opt, _ = trial.learner(path, parent, cfg)
    start = trial.state_hash(net, opt)
    seqs, evidence = trial.trajectory(item, net, None, EXE, None, 12)
    net.configure_indexing('padding')
    net.train()
    layout = stage(seqs, net.spec, 'cpu', LIBRARY)
    c = layout.cache
    indexed = [(s, i) for s in seqs for i in range(0, len(s.rows), 16)]
    require(all(c.index[id(s), i] == j for j, (s, i) in enumerate(indexed)), 'Wrong block order')
    layout.columns = torch.arange(max(320, len(layout.columns)))
    c.apos = torch.arange(max(24, len(c.apos)))
    checks = []
    for key in encoder.CAPACITIES:
        # Exercise each graph shape with the first 64 eligible complete or
        # partial blocks. Never truncate trajectories to fit smaller menus.
        eligible = [i for i, (_, a, _, _) in enumerate(c.shapes)
                    if a <= key[3] and np.all(layout.widths[i] <= key[:3])]
        require(len(eligible) >= 64, 'Need 64 eligible blocks')
        chosen = eligible[:64]
        checks.append(compare(net, opt, cfg, layout, key, indexed, chosen))
    require(trial.state_hash(net, opt) == start, 'Updated model or optimizer')
    return dict(evidence=evidence, checks=checks)


def report():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'Expected CPU')
    torch.set_num_threads(1)
    torch.manual_seed(1140)
    torch.use_deterministic_algorithms(True)
    trial.checked(EXE, trial.ACTOR['cpu'])
    trial.checked(LIBRARY, trial.STAGE['cpu'])
    return {job: verify(job) for job in trial.PINS}


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
