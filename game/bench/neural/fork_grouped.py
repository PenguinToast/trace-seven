"""E1344. Exercise paired targets through the streamed recurrent PPO scorer.

Use fork_grouped.py EXE SHA256 with E1342's CPU environment. This checks
the dynamic route, including reused ID buffers, against ungrouped PPO.
No training runs, checkpoints or optimizers are modified.
"""
from argparse import ArgumentParser
from contextlib import contextmanager
from functools import partial
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import encoder_graph
import fork_epoch as epoch
import fork_update
import ppo_graph
import stream_epoch
import streaming_resident

pilot = epoch.pilot
CUTS = '019a5b3bd3b66c8d82f309cc671af0de0b1ef004e36a7450f52c6f3beeeebd7e'


@contextmanager
def objective(data, mode):
    """Bind the function actually called by ppo_graph.compute in this rollout."""
    require(ppo_graph.update is fork_update.learning.update, 'Unexpected learner override')
    with patch.object(ppo_graph, 'update', fork_update.make_update(data, mode)):
        yield


def deployment_encoder():
    # This parent predates the optional interaction encoders in the working tree.
    path = Path('.neural/circuit-field-e851/.neural/bounded-ab-source/bench/neural/encoder_pack.py')
    require(pilot.base.pin(path) == 'f13257cc6d4bfba423305e16b9a999842d7a25d8b25fcc2ef6ed5ffc3b581454',
            'Changed Summit encoder')
    spec = spec_from_file_location('e1344_encoder_pack', path)
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def check(net, sequences, selected):
    encoder = deployment_encoder()
    library = streaming_resident.LIBRARY.resolve(strict=True)
    require(pilot.base.pin(library) == stream_epoch.LIBRARIES['cpu'], 'Changed CPU packing library')
    layout = streaming_resident.stage(sequences, net.spec, 'cpu', library)
    cache = layout.cache
    staged = fork_update.stage(sequences, selected)
    opt = torch.optim.AdamW(net.requires_grad_(True).train().parameters(), lr=3e-6)
    cfg = SimpleNamespace(length=16, bf16=False, entropy=.003, kl_penalty=.2, mechanics_weight=.2)
    choices = [(s, k//16*16) for s, k, _, _ in selected]
    # A second batch with identical dimensions but no targets, including short histories.
    blank = [(s, (len(s.rows)-1)//16*16) for s in sequences[::2]]
    require(len(choices) == len(blank) > 1 and any(len(s.rows) % 16 for s, _ in blank), 'Missing tail')
    groups = [choices, blank, choices[::-1]]
    ids = [[cache.index[id(s), k] for s, k in group] for group in groups]
    all_ids = np.asarray(ids).flatten()
    shape = (*map(int, layout.widths[all_ids].max(0)), max(cache.shapes[i][1] for i in all_ids))
    batch = encoder_graph.Batch(layout, torch.tensor(ids[0]), shape)
    metrics = {}

    def backward(mode, group, grouped):
        with objective(staged, mode):
            if grouped:
                with (patch.object(encoder_graph, 'encoder_pack', encoder),
                      patch.object(net, 'forward', partial(batch.forward, net))):
                    totals = encoder_graph.compute(net, opt, batch, group, cfg, ppo_graph.CHANGES)
            else:
                totals = ppo_graph.update(net, opt, group, 16, True, False, cfg.entropy, cfg.kl_penalty,
                                          beliefs=False, backward_only=True)
            grad = torch.cat([p.grad.detach().flatten() for p in net.parameters() if p.grad is not None])
            require(torch.isfinite(totals).all() and torch.isfinite(grad).all(), 'Invalid gradient')
            return totals, grad

    fixed = None
    for j, group in enumerate(groups):
        batch.ids.copy_(torch.tensor(ids[j]))
        rows = staged.gather(batch)
        require(torch.equal(rows, staged.host(group)) and int(rows[:, 0].count_nonzero()) ==
                (0 if j == 1 else len(group)), 'Changed order, extra padded target or stale ids')
        general, paired = {}, {}
        for mode in ('ordinary', 'single', 'paired'):
            dense, g = backward(mode, group, False)
            compact, packed = backward(mode, group, True)
            torch.testing.assert_close(dense, compact, rtol=1e-4, atol=2e-4)
            scale = max(float(g.norm()), 1e-7)
            delta = float((g-packed).norm())/scale
            require(delta < 1e-4, 'Gradient changed in grouped learner')
            metrics[f'{j}/{mode}'] = delta
            general[mode], paired[mode] = g, packed
        for gradients in (general, paired):
            for name in ('single', 'paired'):
                require(torch.equal(gradients['ordinary'], gradients[name]) == (j == 1),
                        'Wrong actor target occupancy')
        if j == 0:
            fixed = paired['paired']
        if j == 2:
            require(float((paired['paired']-fixed).norm()/fixed.norm()) < 1e-4, 'Changed reordered targets')
    return metrics


def run(exe, pin, *, scorer=check):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and pilot.base.pin(exe) == pin, 'Expected CPU and pinned executable')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1342)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = pilot.trial.load(0)
    spec.update(games=pilot.N, parallel=pilot.N, pairs=spec['pairs'][:pilot.N])
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'work.json'
        pilot.base.save(work, spec)
        seqs, selected, stats, live, cuts = epoch.fork_batch.collect(net, exe, work, spec['seed'])
    require(epoch.sha256(json.dumps(live).encode()).hexdigest() == epoch.LIVE
            and epoch.sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest() == CUTS
            and pilot.base.pin(exe) == pin and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'],
            'Expected same audited trajectories')
    return scorer(net, seqs, selected)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True))
