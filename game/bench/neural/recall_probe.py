"""E694. Cross-fit readouts of what the Runner knows, on archived E686 games.

From game/ use python -IB bench/neural/recall_probe.py with Bun on PATH.
No training or policy changes. Every row for a deal stays in one fold.
"""
import base64
from hashlib import sha256
from io import BytesIO
from itertools import groupby
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from continued_source import ROOT
from model import batch_rows, load
from stream_fixture import require

# The checkpoint BEFORE each last rollout, never fitted to that rollout.
PINS = dict(a='ace39879b1ab27f7eab5af29ec084e6026fe3431ae10af3db8c4488991d00cc0',
            b='8422969c5c2352d56b80fb243c7d1be13ef7f5bff27306258ccd422fdc85a8dc')
SLOTS = list(range(0, 432, 19))
SOURCES = ('now', 'reset', 'recurrent')
TASKS = ('rd', 'hq')


def frozen(arm):
    data = (ROOT/(arm+'-graph')/'0022.pt').read_bytes()
    require(sha256(data).hexdigest() == PINS[arm], 'Wrong pre-rollout policy')
    spec = torch.load(BytesIO(data), weights_only=True, map_location='cpu')['schema']
    net, state = load(BytesIO(data), spec, 'cpu')
    require(state['metadata']['teacher_free'] is True and net.width == 192 and
            spec['profile'] == 'manual-compact-9-pass', 'Different Scratch policy')
    return net.eval()


@torch.inference_mode()
def features(net, frames):
    """Extract board/menu encoding and two matched GRU outputs without labels."""
    hidden = torch.zeros(1, net.width)
    blocks = []
    for i in range(0, len(frames), 96):
        rows = frames[i:i+96]
        batch = batch_rows(rows, net.device, net.spec)
        require((batch[0][:, 0] == 1).all().item(), 'Mixed seat history')
        seen = []
        hook = net.history.register_forward_hook(lambda _, args, out: seen.append((args[0], out[0])))
        try:
            _, _, _, hidden = net(*batch, hidden=hidden, compute_belief=False)
        finally:
            hook.remove()
        [(current, actual)] = seen
        require(current.shape == (1, len(rows), net.width) and torch.equal(actual[:, -1], hidden),
                'Missing recurrent history')
        # Same frozen GRU, zero history for each observation. This controls
        # for nonlinear transforms and the size of the additional readout.
        reset = net.history(current.transpose(0, 1))[0][:, 0]
        blocks.append(torch.cat([current[0], reset, actual[0]], 1))
    return torch.cat(blocks).numpy().astype(np.float64)


def collect():
    lines = subprocess.check_output(['bun', 'bench/neural/offline/recall_coverage.ts',
                                     ROOT.parent, '--frames']).splitlines()
    summary = json.loads(lines.pop())
    require(summary['all']['games'] == 46 and summary['all']['runnerRows'] == len(lines),
            'Incomplete replay')
    groups = groupby(map(json.loads, lines), lambda row: (row['arm'], row['deal']))
    result = {}
    for arm in 'ab':
        net = frozen(arm)
        indices, features_by_game, labels = [], [], []
        for deal in SLOTS:
            key, stream = next(groups)
            require(key == (arm, deal), 'Wrong registration order')
            rows = list(stream)
            frames = [np.frombuffer(base64.b64decode(r['frame'], validate=True), '<i2') for r in rows]
            x = features(net, frames)
            mask = [r['menu'] for r in rows]
            features_by_game.append(x[mask])
            indices.extend([deal]*sum(mask))
            labels.extend([[r[t] for t in TASKS] for r in rows if r['menu']])
        y = np.asarray(labels, dtype=np.float64)
        require(y.shape == (summary[arm]['menus'], 2) and
                y.sum(0).tolist() == [summary[arm][t] for t in TASKS], 'Wrong Runner menus')
        result[arm] = np.array(indices), np.concatenate(features_by_game), y
    require(next(groups, None) is None, 'Trailing games')
    return result


def crossfit(groups, features, targets):
    """Predict both facts together with the same fixed, train-only ridge fit."""
    require(len(groups) == len(features) == len(targets) and set(groups) == set(SLOTS) and
            np.isfinite(features).all() and np.isin(targets, [0, 1]).all(), 'Invalid observations')
    predicted = np.full_like(targets, np.nan, dtype=np.float64)
    for fold in range(5):
        test = (groups // 19) % 5 == fold
        x, y = features[~test], targets[~test]
        mean, scale = x.mean(0), x.std(0).clip(1e-6)
        z = (x - mean) / scale
        bias = y.mean(0)
        weights = np.linalg.solve(z.T @ z + np.eye(z.shape[1]) * (.1 * len(x)), z.T @ (y - bias))
        predicted[test] = bias + ((features[test] - mean) / scale) @ weights
    require(np.isfinite(predicted).all(), 'Missing held-out predictions')
    return predicted.clip(0., 1.)


def losses(groups, x, labels):
    now, reset, history = np.split(x, 3, axis=1)
    inputs = [now, np.column_stack((now, reset)), np.column_stack((now, history))]
    return np.stack([(crossfit(groups, a, labels) - labels)**2 for a in inputs], axis=1)


def report(data):
    out = {}
    both = []
    for arm in 'ab':
        g, x, y = data[arm]
        loss = losses(g, x, y)
        out[arm] = dict(menus=len(g), positive=y.sum(0).tolist(), brier=loss.mean(0).tolist())
        both.append((g, loss))
    g = np.concatenate([k for k, _ in both])
    loss = np.concatenate([v for _, v in both])
    # Fixed fitted scores, resampling all observations for the same public
    # registration slot across BOTH policies together, including both sides
    # of each model comparison. Descriptive, not new independent fits.
    sums = np.stack([loss[g == j].sum(0) for j in SLOTS])
    counts = np.array([(g == j).sum() for j in SLOTS])
    samples = np.random.default_rng(694).integers(len(SLOTS), size=(5000, len(SLOTS)))
    means = sums[samples].sum(1) / counts[samples].sum(1)[:, None, None]
    delta = means[:, 2] - means[:, 1]
    out.update(tasks=TASKS, features=SOURCES, pooled=loss.mean(0).tolist(),
               recurrent_minus_reset=(loss[:, 2]-loss[:, 1]).mean(0).tolist(),
               paired95=np.quantile(delta, [.025, .975], axis=0).tolist())
    return out


if __name__ == '__main__':
    torch.set_num_threads(1)
    print(json.dumps(report(collect()), allow_nan=False))
