"""E734. Fixed training-only Runner play offsets on compact-9 menus.

Create PlayPrior(net.spec, mode, net.device) once before capture. Apply it
to masked FP32 logits before sampling and before log_softmax in both PPO
passes and audit/recovery. Omit the transform entirely for evaluation.
From game/ run python -IB bench/neural/play_prior.py for a cached CPU proof.
"""
from functools import lru_cache
from hashlib import sha256
import json
import os
from pathlib import Path

if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    for key in ('OMP_NUM_THREADS', 'MKL_NUM_THREADS', 'OPENBLAS_NUM_THREADS'):
        os.environ[key] = '1'
import numpy as np
import torch


CARDS = '3c33cbd9d8f2a449aebe5d5b343002540a3ad641794e45cd9996d2c1db5fafa1'
DENSE = '2f0edfe8ec1969bcaf911ebe626c3698e6f8f584b8f8e07a009657d2ba4a03f2'
OFFER = 1.25
COMMON = 1.205
DIMENSIONS = dict(state=48, board=32, actions=36)


@lru_cache(maxsize=1)
def _training():
    """Use only E732's dense training counts. Workers need no simulator or study imports."""
    def read(path, digest):
        raw = (Path('.neural')/path).read_bytes()
        if sha256(raw).hexdigest() != digest:
            raise ValueError('Different play prior training source')
        return json.loads(raw)

    cards = sorted(read('coverage-e652/cards.json', CARDS))
    counts = read('temperature-e656/dense.json', DENSE)['all']
    ids = tuple(row[0] for row in cards)
    if len(set(ids)) != len(ids) or counts['games'] != 2592:
        raise ValueError('Unexpected play prior catalogue')
    runner = np.zeros(len(ids)+1, dtype=bool)
    offered = np.zeros_like(runner, dtype=float)
    selected = np.zeros_like(offered)
    for i, (key, _, kind, side, _) in enumerate(cards, 1):
        if side == 'runner' and kind != 'identity':
            runner[i] = True
            row = counts['designs'][key]
            offered[i], selected[i] = row['offered'], row['selected']
            if not 0 <= selected[i] <= offered[i] <= counts['games']:
                raise ValueError('Invalid voluntary play counts')
    return ids, runner, offered, selected


class PlayPrior:
    """No trainable weights, sampling state, input mutation or device reads."""

    def __init__(self, spec, mode, device):
        if mode not in ('offer', 'common'):
            raise ValueError('Expected offer or common play prior')
        if (spec.get('version') != 2 or spec.get('dimensions') != DIMENSIONS
                or spec.get('profile') != 'manual-compact-9-pass'):
            raise ValueError('Play prior requires compact-9 pass')
        ids, runner, offered, selected = _training()
        if tuple(spec['cardIds']) != ids:
            raise ValueError('Incorrect play prior catalogue order')
        if mode == 'offer':
            base = selected.sum()/offered.sum()
            centered = np.log(base*(offered+10)/(selected+10*base))
            shift = np.clip(OFFER*centered, -np.log(32.), np.log(32.))
        else:
            shift = COMMON
        self.offset = torch.tensor(np.where(runner, shift, 0.), dtype=torch.float32, device=device)

    def __call__(self, state, actions, logits):
        if (state.dtype != torch.int32 or actions.dtype != torch.int32 or logits.dtype != torch.float32
                or logits.ndim != 2 or state.shape != (logits.shape[0], 48)
                or actions.shape != (*logits.shape, 36)):
            raise ValueError('Expected compact-9 int32 rows and masked FP32 logits')
        # encode.ts and rust/src/tensor.rs: deciding seat, active seat, action
        # phase and no run. Action columns 0/1 are the 1-based print and kind.
        main = ((state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2)
                & (state[:, 24] == 0))
        ids, kinds = actions[:, :, 0], actions[:, :, 1]
        legal = (kinds != 0) & torch.isfinite(logits)
        voluntary = legal.sum(1, dtype=torch.int32) > 1
        apply = (main & voluntary)[:, None] & legal & (kinds == 4)
        # Map missing or out-of-catalogue ids to the neutral row before
        # gathering, including inactive graph slots and masked padding.
        safe = torch.where((ids > 0) & (ids < self.offset.numel()), ids, 0)
        offset = self.offset.index_select(0, safe.reshape(-1)).view_as(logits)
        return logits + torch.where(apply, offset, 0.)

    def digest(self):
        return sha256(self.offset.detach().cpu().numpy().tobytes()).hexdigest()


def install(model, mode, *, expected=None):
    """Bind once, before capture. State dictionaries keep the ordinary policy."""
    prior = PlayPrior(model.spec, mode, model.device)
    digest = prior.digest()
    if expected is not None and digest != expected:
        raise ValueError('Changed training play offsets')

    def adjust(_module, inputs, output):
        return (prior(inputs[0], inputs[2], output[0]), *output[1:])

    model.register_forward_hook(adjust)
    return digest


def report():
    """Use cached legal rows and TS main flags only. Never replay on a miss."""
    from io import BytesIO
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import reach_exploration as ref

    ref.inputs()
    raw = ref.CACHE.read_bytes()
    if sha256(raw).hexdigest() != ref.PIN or (CARDS, DENSE) != (ref.CARDS, ref.DENSE):
        raise ValueError('Different E732 cache or training inputs')
    with np.load(BytesIO(raw), allow_pickle=False) as z:
        t = dict(z)
    ids, runner, offered, selected = _training()
    spec = dict(version=2, dimensions=DIMENSIONS, profile='manual-compact-9-pass', cardIds=ids)
    low = (offered >= 100) & (selected < 10)
    result = dict(cache=ref.PIN, training=DENSE, new_games=0, replays=0, arms={})
    priors = {k: PlayPrior(spec, k, 'cpu') for k in ('offer', 'common')}
    first = 0
    for arm, sizes in zip('ab', np.split(t['sizes'], 2), strict=True):
        last = first + sizes.sum()
        start, end = t['lengths'][:first].sum(), t['lengths'][:last].sum()
        designs, kinds, p = (t[k][start:end] for k in ('ids', 'kinds', 'p'))
        main, lengths = t['main'][first:last], t['lengths'][first:last]
        first = last
        game = np.repeat(np.arange(len(sizes)), sizes)
        row = np.repeat(np.arange(len(main)), lengths)
        col = np.arange(len(p)) - np.repeat(lengths.cumsum()-lengths, lengths)
        play = (kinds == ref.PLAY) & main[row]
        if not runner[designs[play]].all():
            raise ValueError('Unexpected cached play')
        # E732 stored the typed TS predicate, not all state columns. Rebuild
        # representative main and non-main rows, testing each gate separately
        # in test_play_prior.py. Include a masked padding slot on every row.
        state = torch.zeros((len(main), 48), dtype=torch.int32)
        state[:, :2] = 1
        state[:, 3] = torch.from_numpy(np.where(main, 2, 3).astype(np.int32))
        logits = torch.full((len(main), int(lengths.max())+1), -torch.inf)
        logits[row, col] = torch.from_numpy(np.log(p).astype(np.float32))
        actions = torch.zeros((*logits.shape, 36), dtype=torch.int32)
        actions[row, col, 0] = torch.from_numpy(designs)
        actions[row, col, 1] = torch.from_numpy(kinds)
        results = {}
        for name, prior in priors.items():
            actual = prior(state, actions, logits)
            expected = np.clip(ref.centered(offered, selected)[designs]*OFFER,
                               -np.log(32.), np.log(32.)) if name == 'offer' else COMMON
            offset = np.where(play, expected, 0.)
            baseline = logits.clone()
            baseline[row, col] += torch.from_numpy(offset.astype(np.float32))
            if not torch.equal(actual, baseline):
                raise ValueError('Incorrect padded logits')
            q = actual.double().softmax(1)[row, col].numpy()
            mass = p*np.exp(offset)
            check = mass/np.bincount(row, mass)[row]
            np.testing.assert_allclose(q, check, rtol=5e-6, atol=1e-12)
            metrics, _ = ref.measure(game, row, designs, play, low, p, q)
            results[name] = dict(kl=float(p @ np.log(p/q)/len(main)), **metrics)
        result['arms'][arm] = dict(voluntary=len(main), main=int(main.sum()), **results)
    return result


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    print(json.dumps(report(), indent=2, allow_nan=False))
