"""E610. Reconstruct the legal final-layer features on the E542 opening deals.

On the trusted local CPU, run step_capture.py ARM LANE OUT.npz after
opening_tapes.py. The beneficiary of the fit is always the playing seat.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from queue_streams import WINDOWS
from span_parents import PARENTS


def capture(arm, lane, path, keep, exe, base):
    import torch
    import model
    from native_forward import Forward
    from native_replay import replay

    parent = PARENTS['span-'+arm]['checkpoint']
    raw = (base/(arm+'.pt')).read_bytes()
    require(sha256(raw).hexdigest() == parent and sha256(exe.read_bytes()).hexdigest() == WINDOWS,
            'Incorrect training parent or simulator')
    schema = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')['schema']
    net, data = model.load(BytesIO(raw), schema, 'cpu')
    require(schema['profile'] == 'manual-compact-9-pass' and data['metadata']['teacher_free'] is True
            and net.config == dict(width=192, depth=3, mechanics=True) and net.routes is None
            and net.policy[-1].weight.shape == (2, 192), 'Wrong policy or lineage')
    net.eval().requires_grad_(False)
    head = net.policy[-1]
    policy = Forward(net, None, 432, optimized=True)
    marker = sha256(path.with_suffix('.ready.json').read_bytes()).hexdigest()
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    checked = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    winners = np.array([('corp', 'runner').index(r['winner']) for r in checked])
    include = np.isin(np.arange(432), keep)
    require(tuple(keep) == tuple(range(430)), 'Unexpected training rotation')
    pos = np.zeros(432, dtype=int)
    features, logits, rows, values = [], [], [], []
    pending = []
    start = perf_counter()

    def observe(batch):
        batch = [b for b in batch if include[b['i']]]
        if not batch:
            return
        games = np.array([b['i'] for b in batch])
        info = np.array([np.frombuffer(b['row'], '<i2', count=8) for b in batch])
        count, seat = info[:, 1], info[:, 4]
        require((info[:, 2:4] == [-1, 0]).all() and (count > 0).all()
                and [('corp', 'runner')[s] for s in seat] == [b['side'] for b in batch]
                and len(np.unique(games)) == len(games), 'Unexpected labels, seats or repeated games')
        score, value, *_ = policy.step(batch, bf16=False)
        require(len(pending) == 1, 'Expected one final projection per forward')
        x = pending.pop()
        picked = np.array([choices[g][pos[g]] for g in games])
        pos[games] += 1
        active = count > 1
        if not active.any():
            return
        mask = np.arange(score.size(1)) < count[:, None]
        require(np.array_equal(np.isfinite(score.numpy()), mask) and x.shape == (*score.shape, 192)
                and ((0 <= picked) & (picked < count)).all(), 'Missing legal option or bad pick')
        legal = mask & active[:, None]
        feature = x[legal]
        logit = score.numpy()[legal]
        if not rows:
            output = feature @ head.weight.numpy().T + head.bias.numpy()
            selected = output[np.arange(len(logit)), np.repeat(seat[active], count[active])]
            require(np.allclose(selected, logit, atol=2e-5, rtol=1e-5), 'Incorrect score features')
        features.append(feature)
        logits.append(logit)
        rows.append(np.column_stack((games, seat, count, picked, np.where(winners[games] == seat, 1, -1)))[active])
        values.append(value.numpy()[active])
        if len(rows) in (10, 100, 500):
            print(arm, lane, len(rows), int(pos.sum()), round(perf_counter()-start, 2), flush=True)

    with torch.inference_mode(), head.register_forward_pre_hook(lambda _, args: pending.append(args[0].numpy())):
        proof = replay(path, exe, observe=observe)
    require(proof['complete'] == 432 and not proof['recovered'] and not pending
            and np.array_equal(pos[include], np.array(list(map(len, choices)))[include]),
            'Missing or mismatched training history')
    return dict(features=np.concatenate(features), logits=np.concatenate(logits),
                rows=np.concatenate(rows).astype('<i4'), values=np.concatenate(values),
                arm=arm, lane=lane, parent=parent, marker=marker, simulator=WINDOWS,
                steps=proof['steps'], observations=int(pos.sum()))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arm', choices=['a', 'b'])
    p.add_argument('lane', type=int, choices=[0, 1])
    p.add_argument('out', type=Path)
    p.add_argument('--exe', type=Path, default=Path('.neural/phase-e556/trace7-sim.exe'))
    p.add_argument('--base', type=Path, default=Path('.neural/choice-e570'))
    args = p.parse_args()
    require(not args.out.exists(), 'Choose a new capture')
    import torch
    import opening_tapes
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    path, keep = opening_tapes.load(args.arm, args.lane)
    table = capture(args.arm, args.lane, path, keep, args.exe, args.base)
    require((path, tuple(keep)) == opening_tapes.load(args.arm, args.lane), 'Changed inputs')
    with args.out.open('xb') as out:
        np.savez(out, **table)
    print('voluntary', len(table['values']), 'moves', len(table['logits']), flush=True)
