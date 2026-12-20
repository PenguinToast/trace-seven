"""E800. Measure two-seat reference costs on E769r update 21.

Use the local E733 environment. Score accepted histories twice under
their pre-update policy and its starting weights with independent memory.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_credit import charges, shifts
from dual_report import digest, require
import e769_inputs as parent
import frame_scatter as frames
from paired_credit import advantage
import tail_pairs as tapes


def load(weights, spec):
    net, state = frames.speed.load(weights, spec, 'cuda')
    net.eval()
    require(spec['profile'] == 'manual-compact-9-pass' and state['metadata']['teacher_free'] is True
            and net.width == 192 and net.relation is None, 'Wrong reference model')
    return frames.ScatterActor(net, 432, 384)


def score(actor, batches):
    out = []
    for batch in batches:
        scores, values, _, _ = actor.step(batch, bf16=True)
        out.append((scores.float().log_softmax(-1).cpu().numpy(), values.cpu().numpy()))
    return out


def play(arm):
    path, current, _, _ = tapes.inputs(arm, 21)
    original = parent.PARENTS[arm]
    require(digest(original.read_bytes()) == parent.HASHES[arm], 'Different reference policy')
    spec = torch.load(current, map_location='cpu', weights_only=True)['schema']
    batches = tapes.extract(arm, 21)
    live, fixed = [load(p, spec) for p in (current, original)]
    initial = score(live, batches)
    prior = score(fixed, batches)
    fixed._history.zero_()
    start = perf_counter()
    replay = score(fixed, batches)
    elapsed = perf_counter()-start
    rows = [[] for _ in range(432)]
    fingerprint = sha256()
    for batch, (logp, values), (ref, _), (check, _) in zip(batches, initial, prior, replay, strict=True):
        require(np.array_equal(ref, check), 'Changed reference')
        fingerprint.update(ref.tobytes())
        moves = np.array([r['move'] for r in batch])
        k, d = charges(logp, ref, moves)
        for t, item in enumerate(batch):
            rows[item['i']].append((item['side'] == 'runner', not tapes.singleton(item), k[t], d[t], values[t]))
    receipts = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    summary = [[], []]
    total = []
    for i, game in enumerate(rows):
        side, active, k, d, v = np.array(game).T
        active = active.astype(bool)
        g, y = shifts(side, active, k, d)
        total.append(k[side == 1].sum()-k[side == 0].sum())
        winner = receipts[i]['winner']
        require(winner in ('corp', 'runner'), 'Missing winner')
        for seat in (0, 1):
            use = (side == seat) & active
            a = advantage(v[use], 1 if seat == (winner == 'runner') else -1)
            summary[seat].append(np.array([k[use], d[use], g[use], y[use], a]))
    out = {}
    for name, seat in zip(('corp', 'runner'), summary):
        k, d, g, y, a = np.concatenate(seat, 1)
        out[name] = dict(choices=len(k), cost_per_game=k.sum()/432, kl=k.mean(),
                         sampled=d.mean(), rms_actor=np.mean(a*a)**.5,
                         rms_change_per_unit=np.mean(g*g)**.5,
                         target_p99_per_unit=np.quantile(abs(y), .99),
                         actor_rms_ratio={str(c): np.linalg.norm(c*g)/np.linalg.norm(a) for c in (.01,.03,.1)})
    return dict(arm=arm, digest=fingerprint.hexdigest(), warm_s=elapsed, rows=sum(map(len, rows)),
                reference_MiB=torch.cuda.max_memory_allocated()/2**20, net_p95=np.quantile(abs(np.array(total)), .95),
                **out)


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    with frames.device_lock(), frames.ordered():
        for arm in 'ab':
            with torch.inference_mode(), frames.speed.prefill(None):
                print(json.dumps(play(arm), allow_nan=False), flush=True)
            torch.cuda.empty_cache()
