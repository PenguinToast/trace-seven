"""E604. CPU checks of group-masked cross reads on verified E428 histories.

The two passes use the same archived choices with frozen FP32 log probabilities,
values and seat memories recomputed for both arms. No checkpoint is published.
"""
import argparse
from contextlib import nullcontext
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import learning
import model
from native import native_optimizer
from native_forward import Forward
from native_replay import replay
from ppo_bench import state_digest
from resident import Resident
from union_reads import Layout, grouped
import update_transfer as transfer


def collect(files, parent, exe, path, stride):
    for suffix in ('.json', '.choices.json', '.audit.json'):
        path.with_suffix(suffix).write_bytes(files['lane0/0000'+suffix])
    choices = json.loads(files['lane0/0000.choices.json'])
    winners = json.loads(files['lane0/0000.audit.json'])['checked']
    kept = range(0, 430, stride)
    seats = {(i, side): learning.Sequence([], 1 if winners[i]['winner'] == side else -1, [])
             for i in kept for side in ('corp', 'runner')}
    seen = dict.fromkeys(kept, 0)
    actor = Forward(parent.eval(), None, 432, optimized=True)

    def observe(frame):
        batch = [r for r in frame if r['i'] in seen]
        if not batch:
            return
        logits, value, hidden, _ = actor.step(batch, bf16=False)
        logp = logits.log_softmax(1)
        for j, item in enumerate(batch):
            i = item['i']
            seq = seats[i, item['side']]
            row = np.frombuffer(item['row'], '<i2').copy()
            row[2] = choices[i][seen[i]]
            seq.rows.append(row)
            seq.behavior.append((float(logp[j, row[2]]), float(value[j]), hidden[j].numpy().copy()))
            seen[i] += 1

    proof = replay(path, exe, observe=observe)
    require(proof['complete'] == 432 and not proof['recovered']
            and all(seen[i] == len(choices[i]) for i in seen), 'Incomplete replay')
    for seq in seats.values():
        learning.credit(seq, .8, .95)
    return list(seats.values()), dict(verified=proof['complete'], games=len(kept),
                                      rows=sum(seen.values()), decisions=sum(
                                          int(r[1] > 1) for seq in seats.values() for r in seq.rows))


def snapshot(net, opt):
    grads = {k: p.grad.detach().clone() for k, p in net.named_parameters() if p.grad is not None}
    moments = {f'{i}/{k}': x for i, state in opt.state_dict()['state'].items() for k, x in state.items()}
    return dict(parameters=net.state_dict(), adam=moments, gradients=grads)


def difference(a, b):
    require(a.keys() == b.keys() and a, 'Different tensor coverage')
    peak = 0.
    err = norm = 0.
    for k, x in a.items():
        diff = (x-b[k]).double()
        peak = max(peak, float(diff.abs().max()))
        err += float(diff.square().sum())
        norm += float(x.double().square().sum())
    return dict(max_abs=peak, relative_l2=(err/max(norm, 1e-30))**.5)


def trial(parent, sequences, chunks, size, library):
    net = deepcopy(parent).train()
    net.configure_indexing('padding')
    optimizer = native_optimizer(net, 3e-6)
    start = perf_counter()
    cache = Resident(sequences, net.spec, 16, 'cpu', beliefs=False)
    staged = perf_counter()
    layout = Layout(cache, size, library) if size else None
    ready = perf_counter()
    totals, times = [], []
    dense = projected = 0
    for epoch in chunks:
        tick = perf_counter()
        for batch in epoch:
            selection = layout.gather(batch, net.device) if size else None
            with grouped(net, selection) if size else nullcontext():
                totals.append(learning.update(net, optimizer, batch, 16, True, False, .003, .2,
                                              beliefs=False, resident=cache))
            if size:
                dense += len(batch)*16*selection[2]
                projected += selection[0].numel()
        times.append(perf_counter() - tick)
    end = perf_counter()
    report = dict(group=size, stage_s=staged-start, layout_s=ready-staged, ppo_s=times,
                  total_s=end-start, dense=dense, projected=projected, digest=state_digest(net, optimizer))
    state = snapshot(net, optimizer)
    state['metrics'] = dict(values=torch.stack(totals))
    require(all(torch.isfinite(t).all() for part in state.values() for t in part.values()), 'Nonfinite update')
    return state, report


def run(exe, library, stride, repeats):
    require(1 <= stride <= 430 and repeats >= 1, 'Invalid sample or repeats')
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    root = Path('.neural')
    files = transfer.inputs('ppo-428-a', root)
    data = torch.load(BytesIO(files['scratch.pt']), map_location='cpu', weights_only=True)
    parent, _ = model.load(BytesIO(files['scratch.pt']), data['schema'], 'cpu')
    require('optimizer' not in data and data['metadata']['teacher_free'], 'Unexpected parent')
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        sequences, sample = collect(files, parent, exe, Path(tmp)/'fit.json', stride)
    rng = np.random.default_rng(601)
    chunks = [list(learning.batches(sequences, 16, 1024, rng, bucket=True)) for _ in range(2)]
    print(json.dumps(dict(**sample, batches=list(map(len, chunks)))), flush=True)
    trials, hashes = [], {}
    for i in range(repeats):
        for size in ((0, 8, 16) if not i % 2 else (16, 8, 0)):
            state, stats = trial(parent, sequences, chunks, size, library)
            if size == 0 and i == 0:
                baseline = state
            require(hashes.setdefault(size, stats['digest']) == stats['digest'], 'Changed within an arm')
            stats['difference'] = {k: difference(baseline[k], state[k]) for k in baseline}
            print(json.dumps(stats, allow_nan=False), flush=True)
            trials.append(stats)
    return dict(parent=transfer.PARENT, exe=sha256(exe.read_bytes()).hexdigest(),
                library=sha256(library.read_bytes()).hexdigest(), stride=stride, sample=sample,
                batches=list(map(len, chunks)), trials=trials)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--library', type=Path, required=True)
    parser.add_argument('--stride', type=int, default=54)
    parser.add_argument('--repeats', type=int, default=3)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require(not args.out.exists(), 'Choose a new report')
    report = run(args.exe, args.library, args.stride, args.repeats)
    with args.out.open('x') as stream:
        json.dump(report, stream, indent=2, allow_nan=False)
