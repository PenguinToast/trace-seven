"""Reduce the latent bank on a frozen Scratch parent. No policy or PPO updates.

Use complete seat histories from an authenticated training rotation. Compare
the change in the policy/value outputs to one actual two-pass update on a
different rotation. These are CPU FP32 comparisons on fixed paths.
"""
import argparse
from hashlib import file_digest
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import update_transfer as transfer


def merge(queries, target):
    """Merge equal-size clusters. Minimize total squared error at each level."""
    x = np.array(queries, dtype=np.float64)
    require(x.ndim == 2 and len(x) == 8 and np.isfinite(x).all()
            and target in (1, 2, 4, 8), 'Expected eight finite latent queries')
    groups = [(i,) for i in range(8)]

    def match(ids):
        if not ids:
            return 0., ()
        # At most 105 perfect matchings. Keep ties deterministic.
        def pair(j):
            cost, pairs = match(ids[1:j] + ids[j+1:])
            i, k = ids[0], ids[j]
            return cost + float(np.square(centers[i] - centers[k]).sum()), ((i, k),) + pairs
        return min(pair(j) for j in range(1, len(ids)))

    while len(groups) > target:
        centers = [x[list(g)].mean(0) for g in groups]
        _, pairs = match(tuple(range(len(groups))))
        groups = [groups[i] + groups[j] for i, j in pairs]
    return groups, np.stack([x[list(g)].mean(0) for g in groups]).astype(np.float32)


def errors(reference, prediction, counts):
    """Parent KL, total variation, changed favorite and squared value shift."""
    logp, value = reference
    logits, forecast = prediction
    counts = np.asarray(counts)
    require(logp.shape == logits.shape and logp.ndim == 2
            and value.shape == forecast.shape == counts.shape == (len(logp),)
            and counts.dtype.kind in 'iu' and (counts > 0).all() and (counts <= logp.shape[1]).all(),
            'Misaligned menus')
    valid = np.arange(logp.shape[1]) < counts[:, None]

    def normalize(x):
        x = np.asarray(x, dtype=np.float64)
        require(np.isfinite(x[valid]).all() and np.isneginf(x[~valid]).all(), 'Invalid legal scores')
        return x - np.logaddexp.reduce(x, axis=1, keepdims=True)

    a, b = normalize(logp), normalize(logits)
    kl = (np.exp(a) * (np.where(valid, a, 0.) - np.where(valid, b, 0.))).sum(1)
    tv = .5 * np.abs(np.exp(a) - np.exp(b)).sum(1)
    flipped = a.argmax(1) != b.argmax(1)
    require(np.isfinite(value).all() and np.isfinite(forecast).all(), 'Invalid value')
    return np.stack((kl, tv, flipped, (value.astype(np.float64)-forecast)**2), axis=1)


def score(files, exe, folder, networks, stride):
    from native_forward import Forward
    from native_replay import replay
    path = folder/'score.json'
    for suffix in ('.json', '.choices.json', '.audit.json'):
        path.with_suffix(suffix).write_bytes(files['lane1/0000'+suffix])
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    # Omit the two practice games. Carry every mandatory decision in the GRU.
    keep = set(range(0, 430, stride))
    active = {key: Forward(net, None, 432, optimized=True) for key, net in networks.items()}
    seen = np.zeros(432, dtype=int)
    records = []
    wall = dict.fromkeys(active, 0.)

    def observe(frame):
        batch = [row for row in frame if row['i'] in keep]
        if not batch:
            return
        ids = np.array([row['i'] for row in batch])
        header = np.array([np.frombuffer(x['row'], '<i2', count=5) for x in batch])
        require((header[:, 2:4] == [-1, 0]).all() and len(set(ids)) == len(ids)
                and [('corp', 'runner')[s] for s in header[:, 4]] == [x['side'] for x in batch],
                'Unexpected header or seat')
        seen[ids] += 1
        scores = {}
        # Counterbalance order to limit systematic CPU timing effects.
        order = list(active)
        for key in (order if len(records) % 2 == 0 else reversed(order)):
            start = perf_counter()
            logits, value, *_ = active[key].step(batch, bf16=False)
            wall[key] += perf_counter() - start
            scores[key] = logits.numpy(), value.numpy()
        seat, count = header[:, 4], header[:, 1]
        rows = [errors(scores['parent'], scores[k], count) for k in active if k != 'parent']
        records.append((seat, count, np.stack(rows)))

    proof = replay(path, exe, observe=observe)
    require(proof['complete'] == 432 and all(seen[i] == len(choices[i]) for i in keep)
            and seen.sum() == sum(len(choices[i]) for i in keep), 'Missing or unverified games')
    seat, count, arrays = zip(*records)
    seats, counts = np.concatenate(seat), np.concatenate(count)
    data = np.concatenate(arrays, 1)
    result = dict(games=len(keep), verified=proof['complete'], rows=int(seen.sum()), cpu_s=wall)
    for side, name in enumerate(('corp', 'runner')):
        voluntary = (seats == side) & (counts > 1)
        require(voluntary.any(), 'Expected decisions on both sides')
        stats = result[name] = dict(choices=int(voluntary.sum()))
        for key, values in zip((k for k in active if k != 'parent'), data, strict=True):
            kl, tv, flips, v2 = values[voluntary].T
            stats[key] = dict(kl=kl.mean(), tv=tv.mean(), flip=flips.mean(), value_rms=v2.mean()**.5,
                              tv95=np.quantile(tv, .95))
    return result


def run(job, stride, exe):
    import torch
    import model
    require(1 <= stride <= 430, 'Invalid stride')
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    with exe.open('rb') as stream:
        binary = file_digest(stream, 'sha256').hexdigest()
    root = Path('.neural')
    files = transfer.inputs(job, root)
    spec = torch.load(BytesIO(files['scratch.pt']), map_location='cpu', weights_only=True)['schema']
    require(spec['profile'] == 'manual-compact-9-pass', 'Wrong profile')
    nets, groups = {}, {}
    for key, path in [('parent', 'scratch.pt'), ('updated', 'lane0/0000.pt')]:
        net, state = model.load(BytesIO(files[path]), spec, 'cpu')
        require(state['metadata']['teacher_free'] is True, 'Unexpected ancestry')
        nets[key] = net.eval().requires_grad_(False)
    for size in (4, 2, 1):
        key = str(size)
        groups[key], vector = merge(nets['parent'].queries.numpy(), size)
        small = model.Policy(spec, **nets['parent'].config, latent_tokens=size)
        small.load_state_dict({**nets['parent'].state_dict(), 'queries': torch.from_numpy(vector)})
        nets[key] = small.eval().requires_grad_(False)
    with torch.inference_mode(), tempfile.TemporaryDirectory(dir=root) as tmp:
        result = score(files, exe, Path(tmp), nets, stride)
    return dict(job=job, archive=transfer.JOBS[job], exe=binary, groups=groups, stride=stride, **result)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('job', choices=transfer.ORDERED)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--stride', type=int, default=8)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require(not args.out.exists(), 'Choose a new output')
    result = run(args.job, args.stride, args.exe)
    with args.out.open('x') as out:
        json.dump(result, out, allow_nan=False, indent=2)
    print(json.dumps(result, allow_nan=False))
