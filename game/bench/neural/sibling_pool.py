"""E665. Pool single-update Scratch weights before replaying independent histories.

From game/ run sibling_pool.py NEW --run on the original E510 CPU.
Repeat with the same command to resume complete lanes. Without --run only
read back the scored tables. No ensemble inference, teacher or new play.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_transfer as score
from credit_risk import TABLES
from dual_report import require
from policy_drift import SKIP
from update_transfer import FIELDS, JOBS, ORDERED, SOURCES, capture, inputs


ROOT = Path('.neural')
SIM = ROOT / 'linux-e509/trace7-debug-windows.exe'
EXE = '6a782369f8063b4752c4b1abb6be57384061e376b85d322647a0a10256bead72'
COHORTS = dict(E510=tuple(ORDERED), E516=tuple(SOURCES['cloud-curve-e398']))
KEYS = tuple((job, i) for job in JOBS for i in (0, 1))


def donors(job, lane):
    """Pair only across the opposite lane, with equal total use per child."""
    require((job, lane) in KEYS, 'Unknown lane')
    cohort, = (group for group in COHORTS.values() if job in group)
    return tuple(tuple((j, 1-lane) for j in jobs) for jobs in ((job,), cohort, JOBS))


def average(parent, states):
    """Freeze unused heads at the parent and average policy parameters once."""
    import torch
    require(len(states) in (2, 4) and all(s.keys() == parent.keys() for s in states), 'Invalid actor set')
    out = {}
    for name, ref in parent.items():
        values = [s[name] for s in states]
        require(ref.dtype == torch.float32 and all(x.shape == ref.shape and x.dtype == ref.dtype
                and torch.isfinite(x).all() for x in values), 'Invalid actor weights')
        out[name] = ref if name.startswith(SKIP) else torch.stack(values).double().mean(0).float()
    return out


def old(job, lane):
    bits = (ROOT/'update-e510'/f'{job}-1.npz').read_bytes()
    require(sha256(bits).hexdigest() == TABLES[job], 'Wrong sibling scores')
    with np.load(BytesIO(bits), allow_pickle=False) as source:
        require(source['archive'].item() == JOBS[job] and source['exe'].item() == EXE
                and tuple(source['fields']) == FIELDS, 'Wrong replay')
        return source[f'lane{lane}']


def compare(before, rows):
    require(rows.shape == before.shape and np.isfinite(rows).all()
            and np.array_equal(before[:, :5], rows[:, :5]), 'Changed decisions or outcomes')
    err = np.abs(before[:, 5:7] - rows[:, 5:7]).max()
    require(err < 2e-5, f'Changed parent forecasts or probabilities {err}')
    return err


def path(root, job, lane):
    return root/f'{job}-{lane}.npz'


def run(root):
    import torch
    import model

    device = 'cpu'
    torch.set_num_threads(5)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('highest')
    require(sha256(SIM.read_bytes()).hexdigest() == EXE, 'Wrong simulator')
    root.mkdir(exist_ok=True)
    files = {j: inputs(j, ROOT) for j in JOBS}
    specs = {k: json.loads(files[k[0]][f'lane{k[1]}/0000.json']) for k in KEYS}
    require(len({s['seed'] for s in specs.values()}) == len(KEYS), 'Shared seed')
    source = files[KEYS[0][0]]['scratch.pt']
    schema = torch.load(BytesIO(source), map_location='cpu', weights_only=True)['schema']
    require(schema['profile'] == 'manual-compact-9-pass', 'Wrong policy')
    parent, state = model.load(BytesIO(source), schema, 'cpu')
    require(state['metadata']['teacher_free'] is True, 'Wrong parent')
    children = {}
    for j, i in KEYS:
        _, child = model.load(BytesIO(files[j][f'lane{i}/0000.pt']), schema, 'cpu')
        require(child['metadata']['teacher_free'] is True and child['config'] == state['config'], 'Wrong child')
        children[j, i] = child['model']
    cache = {}

    def pooled(group):
        if group not in cache:
            net, _ = model.load(BytesIO(source), schema, 'cpu')
            net.load_state_dict(average(state['model'], [children[k] for k in group]))
            cache[group] = net.eval().to(device)
        return cache[group]

    parent.eval()
    with torch.inference_mode(), tempfile.TemporaryDirectory(dir=root) as tmp:
        for job, lane in KEYS:
            target = path(root, job, lane)
            if target.exists():
                read(target, job, lane, device)
                continue
            one, two, four = donors(job, lane)
            print('scoring', job, lane, 'seed', specs[job, lane]['seed'], flush=True)
            # capture always returns [parent, nets[1+lane], nets[2-lane]].
            pair = [pooled(two), pooled(four)]
            nets = [parent] + (pair[::-1] if lane else pair)
            rows = capture(files[job], SIM, Path(tmp), lane, nets, 1)
            err = compare(old(job, lane), rows)
            print('maximum parent error', err, flush=True)
            with tempfile.NamedTemporaryFile(dir=tmp, delete=False) as f:
                np.savez(f, rows=rows, device=device, archive=JOBS[job], lane=lane, fields=FIELDS,
                         donors=json.dumps([one, two, four]), exe=EXE)
            Path(f.name).rename(target)


def read(target, job, lane, device=None):
    before = old(job, lane)
    with np.load(target, allow_pickle=False) as saved:
        dev = saved['device'].item()
        require(dev == 'cpu' and device in (None, dev)
                and saved['archive'].item() == JOBS[job] and saved['lane'].item() == lane
                and saved['donors'].item() == json.dumps(donors(job, lane))
                and tuple(saved['fields']) == FIELDS and saved['exe'].item() == EXE, 'Wrong lane or scores')
        rows = saved['rows']
    return before, rows, dev, compare(before, rows)


def summarize(samples):
    scale = 1000 / samples[:, 0, score.N]
    require(np.all(samples[:, :, score.N] == samples[:, :1, score.N]), 'Unpaired scores')
    metrics = dict(raw=samples[:, :, score.RAW], clipped=samples[:, :, score.CLIPPED],
                   cost=samples[:, :, score.FULL], gain=samples[:, :, score.CLIPPED]-samples[:, :, score.FULL])
    return {name: {key: score.interval(scale * (m[:, i] - (m[:, j] if j is not None else 0)))
                   for key, m in metrics.items()}
            for name, i, j in [('single', 0, None), ('pair', 1, None), ('four', 2, None),
                               ('pair_minus_single', 1, 0), ('four_minus_single', 2, 0),
                               ('four_minus_pair', 2, 1)]}


def report(root):
    n = score.GAMES
    weights = np.random.default_rng(665).multinomial(n, np.full(n, 1/n), size=score.DRAWS)
    weights = np.vstack((np.ones(n), weights))
    device, worst, cohorts = None, 0, {}
    for name, jobs in COHORTS.items():
        total = np.zeros((n, 2, 3, score.FULL+1))
        for job in jobs:
            for lane in (0, 1):
                before, rows, device, err = read(path(root, job, lane), job, lane, device)
                worst = max(err, worst)
                ids, counts = np.unique(rows[:, 0], return_counts=True)
                require(np.array_equal(ids, np.arange(n)), 'Incomplete game set')
                groups = np.split(rows[:, 0].argsort(kind='stable'), counts.cumsum()[:-1])
                for i, group in enumerate(groups):
                    for s in (0, 1):
                        single = score.game(before[group], s)[-1]
                        pair, four = score.game(rows[group], s)[[0, -1]]
                        total[i, s] += np.stack([single, pair, four])
        cohorts[name] = (weights @ total.reshape(n, -1)).reshape(len(weights), *total.shape[1:])
    cohorts['pooled'] = sum(cohorts.values())
    counts = cohorts['pooled'][0, :, 0, score.N]
    require(np.array_equal(counts, [343538, 843031]), 'Incomplete score coverage')
    return dict(device=device, maximum_error=worst, choices=counts.tolist(), draws=score.DRAWS,
                seats={side: {k: summarize(x[:, s]) for k, x in cohorts.items()}
                       for s, side in enumerate(score.SIDES)})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--run', action='store_true')
    args = parser.parse_args()
    if args.run:
        run(args.root)
    print(json.dumps(report(args.root), allow_nan=False))
