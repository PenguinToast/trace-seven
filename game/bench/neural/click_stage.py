"""E1272. Stage sparse order labels on the final verified and credited trajectories.

Never change the resident observations, choices or PPO targets. Only the
auxiliary training loss calls gather, with the current graph batch IDs.
"""
from hashlib import sha256
import re

import numpy as np
import torch

from click_order import KINDS, labels


SIDES = ('corp', 'runner')
GAMES, ORDINARY = 432, 430


def main_menu(state):
    # Match plan_features.main_menu without importing any operator modules
    # in the frozen worker. Check for multiple legal moves separately.
    return ((state[..., 0] == 1) & (state[..., 1] == 1) & (state[..., 3] == 2)
            & (state[..., 4] == 0) & (state[..., 14] > 0) & (state[..., 24] == 0))


def _lengths(cache, results, games):
    seats = cache.sequences
    if (len(results) != games or len(seats) != 2*games
            or len({id(seq) for seq in seats}) != len(seats)):
        raise ValueError('Incomplete paired rollout')
    sizes = []
    for j, seq in enumerate(seats):
        game, side = divmod(j, 2)
        end = results[game]
        n = len(seq.rows)
        if (not isinstance(end, dict) or type(end.get('i')) is not int or end['i'] != game
                or end.get('winner') not in SIDES
                or not n or seq.result != (1 if end['winner'] == SIDES[side] else -1)
                or seq.rows[-1][3] != seq.result or seq.rows[-1][4] != side
                or seq.behavior is None or len(seq.behavior) != n
                or any(not isinstance(v, np.ndarray) or v.shape != (n,)
                       for v in (seq.returns, seq.advantages))):
            raise ValueError('Missing credit or out-of-order seat')
        sizes.append(n)
    return np.asarray(sizes, dtype=np.int64)


def _events(cache, sizes, ordinary):
    n = int(sizes.sum())
    moves = len(cache.actions)-1
    blocks = int(((sizes+15)//16).sum())
    device = cache.info.device
    tables = ((cache.info, (n, 6), torch.long), (cache.targets, (n, 4), torch.float32),
              (cache.actions, (moves+1, 36), torch.int16), (cache.states, (n+1, 48), torch.int16),
              (cache.rows, (blocks, 16), torch.long), (cache.valid, (blocks, 16), torch.bool))
    if (cache.length != 16 or moves < n or device.type != cache.device.type
            or any(t.shape != shape or t.dtype != dtype or t.device != device for t, shape, dtype in tables)):
        raise ValueError('Expected compact v2 credited rows')

    lengths = torch.from_numpy(sizes).to(device)
    seat = torch.repeat_interleave(lengths, output_size=n)
    offset, count, choice, successor = cache.info[:, 2:].unbind(1)
    expected = torch.arange(1, n+1, device=device)
    expected.index_fill_(0, lengths.cumsum(0)-1, n)
    state = cache.states[:-1]
    turn = state[:, 2]
    kinds = cache.actions[1:, 1]
    # Check every packed row before using any untrusted menu address as an
    # index. Active block rows must cover each absolute row once in order.
    rows, valid = cache.rows.flatten(), cache.valid.flatten()
    good = ((state[:, 0] == (seat % 2)).all() & (turn >= 0).all()
            & ((turn[1:] >= turn[:-1]) | (seat[1:] != seat[:-1])).all()
            & (successor == expected).all() & (cache.targets[:, 1] == 1).all()
            & ((choice >= 0) & (choice < count) & (count <= 32767)).all()
            & (offset == count.cumsum(0)-count+1).all() & (count.sum() == moves)
            & ((kinds > 0) & (kinds < KINDS)).all()
            & ((rows >= 0) & (rows < n)).all() & (valid.sum() == n)
            & ((rows == valid.cumsum(0, dtype=torch.long)-1) | ~valid).all())
    if not good.item():
        raise ValueError('Changed seat, clock, successor, packed row or legal menu')

    voluntary = (count > 1) & (seat < 2*ordinary)
    by_seat = torch.stack([(voluntary & (seat % 2 == side)).sum() for side in (0, 1)]).tolist()
    where = (voluntary & main_menu(state)).nonzero().flatten()
    chosen = offset.index_select(0, where) + choice.index_select(0, where)
    # Copy only event columns and menu widths back to the operator-independent
    # label builder. Labels use the actual action, never a resampled choice.
    events = torch.stack((where, seat.index_select(0, where)//2, turn.index_select(0, where),
                          cache.actions[:, 1].index_select(0, chosen)), 1).cpu().numpy()
    proof = sha256(sizes.astype('<i8', copy=False).tobytes())
    proof.update(count.short().cpu().numpy().astype('<i2', copy=False).tobytes())
    proof.update(events.astype('<i8', copy=False).tobytes())
    return events, by_seat, proof.hexdigest()


@torch.no_grad()
def stage(cache, results, *, smoke=False):
    """Once per rollout, after all repairs and before the first PPO pass."""
    if hasattr(cache, 'click_order'):
        raise ValueError('Repeated click order staging')
    if type(smoke) is not bool or (smoke and cache.device.type != 'cpu'):
        raise ValueError('Only CPU fixtures use two games')
    games, ordinary = (2, 2) if smoke else (GAMES, ORDINARY)
    sizes = _lengths(cache, results, games)
    events, voluntary, coverage = _events(cache, sizes, ordinary)
    # Independently check coverage of every first voluntary main, including
    # those with a singleton or absent continuation and an all-zero label.
    starts = np.ones(len(events), dtype=bool)
    starts[1:] = (events[1:, 1:3] != events[:-1, 1:3]).any(axis=1)
    expected = events[starts, 0]
    first, delta, stats = labels(events)
    if (not isinstance(first, np.ndarray) or not isinstance(delta, np.ndarray)
            or first.dtype != np.int64 or not np.array_equal(first, expected)
            or delta.dtype != np.float32 or delta.shape != (len(expected), KINDS)
            or not np.isfinite(delta).all() or delta[:, 0].any()
            or not isinstance(stats, dict) or stats.get('events') != len(events)
            or stats.get('roots') != len(first) or not isinstance(stats.get('sha256'), str)
            or not re.fullmatch('[0-9a-f]{64}', stats['sha256'])):
        raise ValueError('Invalid sparse click labels or first-menu coverage')

    n = int(sizes.sum())
    lookup = np.zeros(n, dtype=np.int64)
    lookup[first] = np.arange(1, len(first)+1)
    targets = np.zeros((len(first)+1, KINDS), dtype=np.float32)
    targets[1:] = delta
    cache.click_order = (torch.from_numpy(lookup).to(cache.info.device),
                         torch.from_numpy(targets).to(cache.info.device))
    return dict(games=games, lessons=games-ordinary, rows=n, menus_sha256=coverage, stats=stats,
                corp=dict(voluntary=voluntary[0], eligible=0),
                runner=dict(voluntary=voluntary[1], eligible=len(first)))


def gather(batch):
    """All graph inputs stay on device. Slot zero covers padding and ineligible rows."""
    cache = batch.cache
    lookup, targets = cache.click_order
    rows = cache.rows.index_select(0, batch.ids).flatten()
    valid = cache.valid.index_select(0, batch.ids).flatten()
    slot = lookup.index_select(0, rows).masked_fill_(~valid, 0)
    return targets.index_select(0, slot), slot != 0
