"""E899. Training-only labels for the next four voluntary menus of one seat.

Call stage on the final credited, independently verified E859-style rollout.
Both the streaming and completed-game packers expose the same resident tables.
Only the supervised loss reads gather(). No prediction feeds the policy.
"""
from hashlib import sha256

import numpy as np
import torch


KINDS = 128  # Match model.Policy.kind. Zero is reserved for padding.
GAMES, ORDINARY = 432, 430  # offline/runner_rotation.ts ends in starter, boosted.
SIDES = ('corp', 'runner')
WEIGHTS = (125, 100, 80, 64)  # Exact ratio .8. Delay rounding until loss gather.
TOTAL = sum(WEIGHTS)


def _lengths(cache, results, games):
    sequences = cache.sequences
    if (len(results) != games or len(sequences) != 2*games
            or len({id(s) for s in sequences}) != len(sequences)):
        raise ValueError(f'Expected {games} complete paired games')
    sizes = []
    for index, sequence in enumerate(sequences):
        game, side = divmod(index, 2)
        result = results[game]
        size = len(sequence.rows)
        if (result.get('i') != game or result.get('winner') not in SIDES
                or not size or sequence.result != (1 if result['winner'] == SIDES[side] else -1)
                or sequence.rows[-1][3] != sequence.result or sequence.rows[-1][4] != side
                or sequence.behavior is None or len(sequence.behavior) != size
                or any(not isinstance(x, np.ndarray) or x.shape != (size,)
                       for x in (sequence.returns, sequence.advantages))):
            raise ValueError('Incomplete or out-of-order credited seat')
        sizes.append(size)
    return np.asarray(sizes, dtype=np.int64)


@torch.no_grad()
def stage(cache, results, *, smoke=False):
    """Bind targets to unpadded row numbers once, after all repairs, before PPO."""
    if hasattr(cache, 'future_menu'):
        raise ValueError('Repeated future menu staging')
    if type(smoke) is not bool or (smoke and cache.device.type != 'cpu'):
        raise ValueError('Only CPU fixtures use a two-game schedule')
    games, ordinary = (2, 2) if smoke else (GAMES, ORDINARY)
    sizes = _lengths(cache, results, games)
    n = int(sizes.sum())
    moves = len(cache.actions)-1
    if (cache.length != 16 or cache.info.shape != (n, 6) or cache.states.shape != (n+1, 48)
            or cache.targets.shape != (n, 4) or cache.actions.shape != (moves+1, 36)
            or cache.actions.dtype != torch.int16 or cache.info.dtype != torch.long
            or moves < n):
        raise ValueError('Expected compact v2 credited resident rows')

    device = cache.device
    lengths = torch.from_numpy(sizes).to(device)
    seat = torch.repeat_interleave(lengths, output_size=n)
    offset, count, chosen, following = cache.info[:, 2:].unbind(1)
    expected = torch.arange(1, n+1, device=device)
    expected.index_fill_(0, lengths.cumsum(0)-1, n)
    kinds = cache.actions[1:, 1]
    # Validate before using any variable lengths or kind codes as device indices.
    good = ((cache.states[:-1, 0] == (seat % 2)).all() & (following == expected).all()
            & (offset == count.cumsum(0)-count+1).all() & (count.sum() == moves)
            & ((chosen >= 0) & (chosen < count) & (count <= 32767)).all()
            & ((kinds > 0) & (kinds < KINDS)).all() & (cache.targets[:, 1] == 1).all())
    if not good.item():
        raise ValueError('Invalid seat, successor, action range or kind in credited rollout')

    # A repeated kind is present once regardless of option count or probability.
    # All duplicate writes store the same integer. Never pad to the widest menu.
    presence = torch.zeros((n, KINDS), dtype=torch.int16, device=device)
    owner = torch.repeat_interleave(count, output_size=moves)
    presence.view(-1).index_fill_(0, owner.mul_(KINDS).add_(kinds), 1)
    voluntary = ((count > 1) & (seat < 2*ordinary)).nonzero().flatten()
    histories = seat.index_select(0, voluntary)
    horizon = len(WEIGHTS)
    source = voluntary[:-horizon]
    # Histories are contiguous. Equal sequence IDs at both ends prove all
    # intermediate choices belong to this game and seat, even across blocks.
    same = histories[:-horizon] == histories[horizon:]
    valid = torch.zeros(n, dtype=torch.bool, device=device)
    valid.index_copy_(0, source, same)
    menus = presence.index_select(0, voluntary)
    delta = menus[:len(source)].mul(-TOTAL)
    for step, weight in enumerate(WEIGHTS, 1):
        delta.add_(menus[step:step+len(source)], alpha=weight)
    delta.masked_fill_(~same[:, None], 0)
    # Reuse the temporary, with zeroes for lessons, forced prompts and endings.
    targets = presence.zero_().index_copy_(0, source, delta)

    # Commit to the inputs that determine every label, without a dense readback.
    proof = sha256(sizes.astype('<i8').tobytes())
    proof.update(torch.cat((count.short(), kinds)).cpu().numpy().astype('<i2', copy=False))
    receipt = dict(games=games, lessons=games-ordinary, rows=n, weights=list(WEIGHTS),
                   menus_sha256=proof.hexdigest())
    counts = torch.stack([(histories % 2 == side).sum() for side in range(2)]
                         + [(same & (histories[:-horizon] % 2 == side)).sum() for side in range(2)]).tolist()
    for i, side in enumerate(SIDES):
        receipt[side] = dict(voluntary=counts[i], eligible=counts[i+2])
    cache.future_menu = targets, valid
    return receipt


def gather(batch):
    """Return FP32 changes [rows, KINDS] and a bool mask for the live graph IDs."""
    cache = batch.cache
    targets, valid = cache.future_menu
    rows = cache.rows.index_select(0, batch.ids).flatten()
    real = cache.valid.index_select(0, batch.ids).flatten()
    eligible = real & valid.index_select(0, rows)
    delta = targets.index_select(0, rows).float().div_(TOTAL)
    return delta.masked_fill_(~eligible[:, None], 0), eligible
