"""E906. CPU-only E899 probes on frozen first-update E859 readouts.

Run from operator game/ with the training Python and CUDA hidden.
Loss is E899's sum over 128 kinds, averaged over eligible decisions.
Bootstrap draws resample whole held-out games, paired across all conditions
and seats. Intervals condition on the two fitted heads for this parent.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from future_menu import KINDS, ORDINARY, SIDES, TOTAL
from future_objective import Forecast, RATE, WEIGHT, require


BASE = Path('.neural/forecast-e906')
SEED, PASSES, BATCH, DRAWS = 906, 2, 1024, 10000
HELD = np.arange(4, ORDINARY, 5)
METHODS = ('chosen', 'zero', 'substitute_mean', 'fitted_mean')
# Parent, certified E859 marker, and complete future_capture.py table bytes.
PINS = {
    'relay-a': ('a0708a7aa3d47cdd1864a85818b2804366179457059e63d45871792401d1f1b0',
                '2a18a8d9605fffd8f38d58bd248db08b17cb9ed1f43e16ff39bb93b689b78db8',
                'd8049f01c4a74915b9bf12569df7d39b635383bf6d0500c82d45ecf182a45477'),
    'relay-b': ('0d5143abcb66cae006811be2fb07ee753fe60945220d92aa80038fc2f245a14d',
                '2ad1fce3f8bed7d747050ec053e9d210d235f750224d2999d186c3f372639176',
                '34e759811ac4582619bf1a29bedc0eddc0ae7ec87674ef23bfbbea4d4d7caf0f'),
}


def load(job):
    parent, marker, pin = PINS[job]
    path = BASE/(job+'.npz')
    require(path.is_file() and path.resolve(strict=True) == path.absolute(), 'Unexpected table path')
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed frozen capture')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(set(data.files) == {'game', 'side', 'change', 'chosen', 'mean', 'parent', 'marker'}
                and data['parent'].item() == parent and data['marker'].item() == marker, 'Wrong parent or update')
        game, side, change, chosen, mean = (data[k] for k in ('game', 'side', 'change', 'chosen', 'mean'))
    n = len(game)
    require(game.shape == side.shape == (n,) and game.dtype == side.dtype == np.int64
            and np.isin(side, (0, 1)).all() and np.array_equal(np.unique(game), np.arange(ORDINARY))
            and chosen.shape == mean.shape == (n, 192) and chosen.dtype == mean.dtype == np.float32
            and np.isfinite(chosen).all() and np.isfinite(mean).all()
            and change.shape == (n, KINDS) and change.dtype == np.int16 and not change[:, 0].any()
            and -TOTAL <= change.min() <= change.max() <= TOTAL, 'Invalid eligible readouts or labels')
    return game, side, torch.from_numpy(chosen), torch.from_numpy(mean), torch.from_numpy(change).float().div_(TOTAL)


def batches(game, side):
    """Shuffle blocks of up to 16 consecutive eligible rows from one seat."""
    train = np.flatnonzero(game % 5 != 4)
    key = 2*game + side
    order = train[np.argsort(key[train], kind='stable')]
    segments = np.split(order, 1+np.flatnonzero(np.diff(key[order])))
    blocks = [s[i:i+16] for s in segments for i in range(0, len(s), 16)]
    rng = np.random.default_rng(SEED)
    for _ in range(PASSES):
        rng.shuffle(blocks)
        for start in range(0, len(blocks), BATCH//16):
            yield torch.from_numpy(np.concatenate(blocks[start:start+BATCH//16]))


def fit(game, side, chosen, mean, target):
    """Identical initial weights and block order, independent optimizers."""
    heads = [Forecast(chosen.size(1), 'probe', 'cpu') for _ in range(2)]
    for ids in batches(game, side):
        labels = target.index_select(0, ids)
        mask = torch.ones(len(ids), dtype=torch.bool)
        for head, x in zip(heads, (chosen, mean), strict=True):
            loss, _ = head.objective(x.index_select(0, ids), labels, mask)
            loss.backward()
            require(torch.isfinite(head.step()).item(), 'Nonfinite forecast gradient')
    for head in heads:
        head.snapshot(0)
    return heads


@torch.no_grad()
def errors(heads, chosen, mean, target):
    chosen_head, mean_head = heads

    def squared(head, x):
        y = torch.nn.functional.linear(x, head.weight, head.bias)
        return (y-target).square().sum(1)

    losses = torch.stack([squared(chosen_head, chosen), target.square().sum(1),
                          squared(chosen_head, mean), squared(mean_head, mean)], 1)
    require(torch.isfinite(losses).all().item(), 'Nonfinite evaluation')
    return losses.numpy()


def summarize(game, losses, draws):
    """Positive reductions favor the chosen-action head. Weight rows as in E899."""
    require(np.isin(game, HELD).all(), 'Training game in evaluation')
    counts = np.bincount(game, minlength=ORDINARY)[HELD]
    require((counts > 0).all(), 'Missing held-out seat')
    sums = np.stack([np.bincount(game, w, minlength=ORDINARY)[HELD] for w in losses.T], 1)
    score = sums.sum(0)/counts.sum()
    boot = sums[draws].sum(1)/counts[draws].sum(1)[:, None]
    reduction = {}
    for i, name in enumerate(METHODS[1:], 1):
        delta = boot[:, i]-boot[:, 0]
        gain = score[i]-score[0]
        reduction[name] = dict(menu=gain, ci95=np.quantile(delta, [.025, .975]).tolist(),
                               percent=100*gain/score[i] if score[i] else None)
    return dict(games=len(HELD), rows=len(game), menu_error=dict(zip(METHODS, score)),
                mse=dict(zip(METHODS, score/KINDS)), reduction=reduction)


def evaluate(job):
    game, side, chosen, mean, target = load(job)
    heads = fit(game, side, chosen, mean, target)
    test = np.flatnonzero(game % 5 == 4)
    losses = errors(heads, chosen[test], mean[test], target[test])
    draws = np.random.default_rng(SEED+1).integers(len(HELD), size=(DRAWS, len(HELD)))
    seats = {}
    for index, seat in enumerate(SIDES):
        ids = side[test] == index
        seats[seat] = summarize(game[test][ids], losses[ids], draws)
    return dict(parent=PINS[job][0], marker=PINS[job][1], table=PINS[job][2], seats=seats,
                steps_per_head=heads[0].steps, train_rows=len(game)-len(test))


if __name__ == '__main__':
    require(not torch.cuda.is_available(), 'Run CPU only with CUDA hidden')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    print(json.dumps(dict(seed=SEED, draws=DRAWS, passes=PASSES, max_rows=BATCH,
                          train_games=ORDINARY-len(HELD), test_games=len(HELD), weight=WEIGHT, rate=RATE,
                          results={job: evaluate(job) for job in PINS}), allow_nan=False, indent=2))
