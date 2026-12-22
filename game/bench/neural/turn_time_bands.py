"""E1499. Predict when a Runner action pays off without changing its total return.

Run turn_time_bands.py in the E1492 environment. The five paired suffixes
enter only the scorer. All future estimates are ordinary training targets.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from long_credit import credit
from turn_menu_future import SEEDS, N, SIZES, menu, require, source, summarize

ARMS = ('timed', 'shuffled', 'four', 'two')
CONTRASTS = tuple(('timed', other) for other in ARMS[1:])


def portions(game, turn, residual):
    """Cut after one decision, then at the 1, 2 and 4 round landmarks.

    The last pre-terminal decision gets the whole residual in the first
    bin. Once a trajectory ends or skips a boundary, duplicate cuts imply
    a zero contribution. No difference crosses a game boundary.
    """
    four, _ = credit(game, turn, residual, 4)
    two, _ = credit(game, turn, residual, 2)
    one = menu.panel.ordinary.landmarks(game, turn, residual, 1)
    step = residual.copy()
    i = np.flatnonzero(game[1:] == game[:-1])
    step[i] -= residual[i+1]
    cuts = np.stack((step, one, two, four), axis=1).astype(np.float64)
    bands = np.diff(cuts, axis=1, prepend=0.)
    require(np.allclose(bands.cumsum(1), cuts, atol=1e-7) and np.abs(bands).max() <= 2,
            'Invalid return intervals')
    return torch.from_numpy(bands).float(), torch.from_numpy(cuts).float()


def targets(bands, cuts, seed):
    generator = np.random.default_rng(seed+1499)
    order = generator.permuted(np.broadcast_to(np.arange(4), bands.shape), axis=1)
    shuffled = bands.gather(1, torch.from_numpy(order))
    require(torch.equal(shuffled.sort(1).values, bands.sort(1).values)
            and torch.allclose(bands.sum(1), cuts[:, 3], atol=5e-7),
            'Changed cumulative credit')
    return dict(timed=bands, shuffled=shuffled, four=cuts[:, 3:], two=cuts[:, 2:3])


def train(data, query, fit, held, seed, target):
    # Identical readout shape and work for each treatment. For the direct
    # controls the four heads have identical labels and initial parameters.
    table = menu.atoms.encode(target.flatten()).reshape(len(fit), -1, 33)
    count = table.shape[1]
    require(count in (1, 4), 'Wrong number of cuts')
    table = table.expand(-1, 4, -1)
    torch.manual_seed(seed)
    net = menu.Context(192+menu.WIDTH, table[:, 0].sum(0))
    net.output = nn.Linear(32, 4*33)
    with torch.no_grad():
        net.output.weight.zero_()
        net.output.bias.copy_((table.sum(0)+.5).log().flatten())
    opt = torch.optim.AdamW(net.parameters(), lr=.002)
    order = torch.Generator().manual_seed(seed+2)
    for _ in range(3):
        for pos in torch.randperm(len(fit), generator=order).split(256):
            ix = fit[pos.numpy()]
            out = net(data['x'][ix], data['mean'][ix]).reshape(-1, 4, 33)
            loss = -(table[pos]*out.log_softmax(-1)).sum(-1).mean()
            opt.zero_grad(set_to_none=True)
            loss.backward()
            opt.step()
    with torch.no_grad():
        scores = net(query['x'][held], query['mean'][held]).reshape(len(held), 2, 4, 33)
        expected = scores.softmax(-1).double() @ menu.atoms.SUPPORT.double()
        require(torch.isfinite(expected).all() and
                (count == 4 or torch.allclose(expected, expected[..., :1], atol=1e-6)),
                'Invalid direct forecast')
        gap = (expected[:, 0]-expected[:, 1])/2
        return (gap.sum(1) if count == 4 else gap.mean(1)).numpy()


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, layout, mismatch = source.training(folder)
    query = source.paired(folder, layout)
    ids = query['ids']
    require(np.array_equal(data['game'] % N, data['match'] % N), 'Wrong registration map')
    bands, cuts = portions(data['game'], data['turn'], data['residual'])
    require(torch.equal(cuts[:, 2], data['two']), 'Different E1492 credit')
    predictions = {arm: np.full((len(SEEDS), len(ids)), np.nan) for arm in ARMS}
    for fold in range(3):
        fit = np.flatnonzero(data['match'] % 3 != fold)
        held = np.flatnonzero(ids % N % 3 == fold)
        require(len(fit) == SIZES[fold] and len(held) == (557, 553, 565)[fold], 'Changed split')
        for slot, seed in enumerate(SEEDS):
            for arm, target in targets(bands[fit], cuts[fit], seed).items():
                predictions[arm][slot, held] = train(data, query, fit, held, seed, target)
            print('Verified', fold, seed, flush=True, file=sys.stderr)
    scores = summarize(ids, query['wins'], predictions, arms=ARMS, pairs=CONTRASTS, seed=1499)
    return dict(seeds=SEEDS, mismatch=mismatch, nonzero=bands.count_nonzero(0).tolist(), **scores)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
