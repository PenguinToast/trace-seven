"""E1011. Measure historical replay's sensitivity to BF16 behavior targets.

From the operator game directory run anchor_precision.py E983_ATTEMPT
with CUDA disabled. Recompute targets at identical incoming states on
CPU and measure gradients on a common PPO path. This is a precision
diagnostic. CPU kernels do not reproduce the GPU graphs.
"""
from dataclasses import replace
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_sensitivity import run, cosine, flat_penalty
from dual_report import require


@torch.no_grad()
def targets(net, chunks, bf16):
    from anchor_memory import batch, _logs
    inputs, _, active = batch(chunks, net)
    with torch.autocast('cpu', dtype=torch.bfloat16, enabled=bf16):
        logits = net(*inputs, compute_belief=False)[0]
    logp = logits.float().log_softmax(1)
    result = []
    for i, chunk in enumerate(chunks):
        menus = tuple(_logs(logp[16*i+j, :int(np.frombuffer(row, dtype='<i2')[1])].numpy(),
                            int(np.frombuffer(row, dtype='<i2')[1])) for j, row in enumerate(chunk.rows))
        result.append(replace(chunk, targets=menus))
    return result, logp[active], str(logits.dtype)


def measure(job, net, state, archived, seqs, learning, penalty, seed, steps, passes):
    from anchor_memory import Chunk, _visible
    require(passes == 2 and 180 <= steps <= 220, 'Unexpected schedule')
    rng = np.random.default_rng(seed)
    # Reserve two games for each seat. Use the same real visible rows
    # and exact incoming memories from the FP32 CPU reconstruction.
    draws = []
    for seat in (0, 1):
        pool = []
        for j in range(seat, 4, 2):
            seq = seqs[j]
            for start in range(0, len(seq.rows)-15, 16):
                rows = seq.rows[start:start+16]
                if any(r[1] > 1 for r in rows):
                    pool.append(Chunk(j//2, seat, start, seq.behavior[start][2].tobytes(),
                                      tuple(_visible(row, seat) for row in rows),
                                      tuple(np.full(int(r[1]), -np.log(r[1]), dtype='<f4').tobytes() for r in rows)))
        rng.shuffle(pool)
        require(len(pool) >= 8, 'Insufficient full blocks')
        fp, full, a = targets(net, pool[:8], False)
        mixed, low, b = targets(net, pool[:8], True)
        legal = torch.isfinite(full)
        require(torch.equal(legal, torch.isfinite(low)) and a == 'torch.float32', 'Changed targets')
        changed = int((full.argmax(1) != low.argmax(1)).sum())
        draws.append((fp, mixed))
        print(json.dumps(dict(job=job, seat=seat, logits=b, menus=len(full), switched=changed,
                              peak_log_delta=(full[legal]-low[legal]).abs().max().item())), flush=True)
    batches = [x for x in learning.batches(seqs[4:], 16, 1024, rng, bucket=True) if len(x) == 64]
    require(batches, 'No full fresh batches')
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False, foreach=False)
    opt.load_state_dict(state)
    params = tuple(net.parameters())

    def report(i):
        for seat, (fp, mixed) in enumerate(draws):
            p, q = (penalty.measure(net, sample) for sample in (fp, mixed))
            x, y = (flat_penalty(params, obj).double() for obj in (p, q))
            if not i:
                require(abs(p.cost) < 1e-6 and x.norm() < 1e-5, 'FP32 target failed to reproduce')
            print(json.dumps(dict(job=job, seat=seat, step=i, fp=p.cost, bf=q.cost,
                                  delta_norm=float((y-x).norm()), fp_norm=float(x.norm()),
                                  cosine=cosine(x, y) if i else None), allow_nan=False), flush=True)
    report(0)
    for i, blocks in enumerate(batches+batches, 1):
        learning.update(net, opt, blocks, 16, True, False, .003, .2, beliefs=False, backward_only=True)
        torch.nn.utils.clip_grad_norm_(params, 1., error_if_nonfinite=True)
        opt.step()
        if i in (1, 4, 8, 16):
            report(i)
        if i == 16:
            break


if __name__ == '__main__':
    run(Path(sys.argv[1]).absolute(), 2, None, games=32, probe=measure)
