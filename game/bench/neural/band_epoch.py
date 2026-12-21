"""E1141. Rebind the readout route with every actual PPO batch on both passes.

This is an isolated plan for benchmarking. One Plan per immutable rollout
and learner. Never attach this plan to a different trajectory table.
"""
from contextlib import nullcontext
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from band_gradients import BANDS
import menu_bands
from menu_widths import EXE, LIBRARY, ROOT, encoder, trial, require, stage


class Plan(encoder.Plan):
    def __init__(self, layout, cfg, capture):
        super().__init__(layout, cfg, capture)
        c = layout.cache
        # One small readback per rollout. Include it in end-to-end timing.
        self.widths = c.info[c.rows, 3].detach().cpu().numpy()
        require(self.widths.shape == (len(c.index), 16) and self.widths.min() > 0, 'Wrong legal widths')
        self.fixed = {}
        self.schedule = None
        self.reports = []

    def prepare(self, schedule):
        c = self.layout.cache
        require(schedule.cache is c and schedule.next == 0 and
                (self.schedule is None or self.schedule.next == len(self.schedule.chunks)),
                'Incomplete prior pass or different resident tables')
        records, sets = [], []
        over = eager = 0
        for blocks, (_, a) in zip(schedule.chunks, schedule.shapes, strict=True):
            ids = [c.index[id(s), start] for s, start in blocks]
            shape = (*map(int, self.layout.widths[ids].max(0)), a)
            key = encoder.capacity(len(ids), shape)
            if key is None or key[3] > len(c.apos):
                eager += 1
                records.append((None, None))
                continue
            route = menu_bands.routing(self.widths[ids].ravel(), BANDS[key])
            if route is None:
                over += 1
                records.append((key, None))
                continue
            records.append((key, len(sets)))
            sets.append(route)
        self.routes = ()
        self.schedule, self.records = schedule, records
        proof = dict(batches=len(records), packed=len(sets), eager=eager, overflow=over, upload=0)
        if sets:
            # 1,024 observations, at most 24 legal columns. Send one short
            # integer array per shuffle, widen on the execution device.
            raw = np.concatenate(sets)
            require(0 <= raw.min() <= raw.max() < 32768, 'Route exceeds transfer width')
            data = raw.astype(np.int16)
            self.routes = torch.as_tensor(data, device=c.device).long().split([len(v) for v in sets])
            proof.update(upload=data.nbytes, sha256=sha256(data).hexdigest())
        self.reports.append(proof)

    def update(self, net, opt, blocks, *args, **kwargs):
        schedule = kwargs['resident']
        if self.schedule is not schedule:
            self.prepare(schedule)
        pos = schedule.next
        require(pos < len(self.records) and schedule.chunks[pos] is blocks and getattr(net, 'interaction', None) is None,
                'Unexpected batch or objective')
        key, route = self.records[pos]
        if route is None:
            # Even if this key already owns a captured graph, never run
            # on stale addresses when a band overflows.
            with patch.object(self, 'capture', False):
                return super().update(net, opt, blocks, *args, **kwargs)
        source = self.routes[route]
        if key not in self.fixed:
            self.fixed[key] = menu_bands.Packed(BANDS[key], source.clone())
        else:
            self.fixed[key].route.copy_(source)
        with patch.object(net.readout, 'forward', partial(self.fixed[key].apply, net.readout)):
            return super().update(net, opt, blocks, *args, **kwargs)


def vector(net):
    return torch.cat([p.detach().flatten() for p in net.parameters()]).double()


def rehearse(job):
    item = next(trial.inputs(ROOT/job, job))
    cfg = SimpleNamespace(**item[1])
    cfg.device, cfg.bf16, cfg.queued_ppo = 'cpu', False, True
    parent = item[0]['log'][-1]['warm_rate']['parent']
    path = Path('.neural/sweep-field-e1100/weights')/(parent['checkpoint']+'.pt')
    actors = [trial.learner(path, parent, cfg) for _ in range(2)]
    require(trial.state_hash(*actors[0][:2]) == trial.state_hash(*actors[1][:2]), 'Changed starting state')
    seqs, evidence = trial.trajectory(item, actors[0][0], None, EXE, None, 12)
    initial = vector(actors[0][0])
    plans = []
    for (net, opt, rng), cls in zip(actors, (encoder.Plan, Plan), strict=True):
        net.train()
        net.configure_indexing('padding')
        plan = cls(stage(seqs, net.spec, 'cpu', LIBRARY), cfg, False)
        plan.capture = True
        plans.append(plan)
    checks = []
    with patch.object(encoder, 'Replay', trial.Eager):
        for step in range(2):
            rows = []
            for (net, opt, rng), plan in zip(actors, plans, strict=True):
                # The admitted worker has the original submission interface.
                # Install only inside the diagnostic process, as in E1131.
                count = plan.hits + plan.tail
                cache = plan.layout.cache
                with patch.object(trial.learning, 'update', plan.update):
                    row = trial.learning.epoch(net, opt, seqs, cfg, rng, rl=True, resident=cache)
                row['batches'] = plan.hits + plan.tail - count
                if hasattr(cache, '_submitted'):
                    require(cache._submitted['gathers'] == row['batches'], 'Missed submission')
                    del cache._submitted
                rows.append(row)
                trial.native.check_queued_state(net, opt)
            require(actors[0][2].bit_generator.state == actors[1][2].bit_generator.state
                    and all(rows[0][key] == rows[1][key] for key in ('steps', 'choices', 'batches', 'padding'))
                    and set(plans[0].graphs) == set(plans[1].graphs) == set(plans[1].fixed)
                    and plans[1].reports[-1]['packed'] > 0, 'Changed PPO schedule')
            x, y = [vector(a[0])-initial for a in actors]
            cosine = torch.nn.functional.cosine_similarity(x, y, dim=0)
            relative = (x-y).norm()/x.norm()
            require(cosine > .99999 and relative < .003, 'CPU rehearsal drift')
            checks.append(dict(passes=step+1, identical_metrics=rows[0] == rows[1], metrics=rows,
                               cosine=cosine.item(), relative=relative.item(), maximum=(x-y).abs().max().item()))
    return dict(**evidence, passes=checks, routes=plans[1].reports)


def report():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'Expected CPU')
    torch.set_num_threads(1)
    torch.manual_seed(1141)
    torch.use_deterministic_algorithms(True)
    trial.checked(EXE, trial.ACTOR['cpu'])
    trial.checked(LIBRARY, trial.STAGE['cpu'])
    return {job: rehearse(job) for job in trial.PINS}


def sealed():
    """Check the original E1131 worker sources with only this independent diagnostic added."""
    import io
    import subprocess
    from tempfile import TemporaryDirectory
    import zipfile
    import reuse_handoff

    payload, _ = reuse_handoff.registration()
    with TemporaryDirectory(dir=ROOT) as directory:
        with zipfile.ZipFile(io.BytesIO(payload)) as archive:
            archive.extractall(directory)
        target = Path(directory)/'bench/neural'
        for script in ('menu_widths.py', 'menu_bands.py', 'band_gradients.py', 'band_epoch.py'):
            with (target/script).open('xb') as f:
                f.write(Path(__file__).with_name(script).read_bytes().replace(b'\r\n', b'\n'))
        return json.loads(subprocess.check_output([sys.executable, '-IB', str(target/'band_epoch.py')]))


if __name__ == '__main__':
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--sealed', action='store_true', help='Use the E1131 worker runtime')
    print(json.dumps(sealed() if cli.parse_args().sealed else report(), allow_nan=False, sort_keys=True))
