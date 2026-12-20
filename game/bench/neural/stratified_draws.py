"""E811. Sample disjoint parts of [0,1) in one frame of independent games.

The reference sampler takes one 24-bit uniform per game and seat. For
typed binary menus in a group of k = 2^b games, replace the upper b bits
by an independent uniform permutation of the k stratum numbers. Reuse
the other 24-b independent bits as jitter. Each game still has exactly
the original discrete uniform law conditional on the entire past. Draw
from the same legal CDF in the original order. No logit changes.

Only use this with training rollouts. Treat whole rollouts as clusters.
For a TypeScript replacement, reuse the actual original uniform by
seat and draw number, even if the replacement batch is different.
"""
from array import array
from collections import Counter, defaultdict
from hashlib import sha256
import json
import random

import numpy as np


BITS = 24
SIZE = 1 << BITS
MAX_GROUP = 32


def signature(side, row):
    # Read only observation sizes and two visible action kind IDs. Do not
    # inspect answers, outcomes, labels or any other game's policy output.
    pieces, moves = int(row[0]), int(row[1])
    split = 52 + 32*pieces
    if min(pieces, moves) < 1 or len(row) != split + moves*36 + pieces:
        raise ValueError('Expected complete compact v2 observation')
    if moves == 2:
        a, b = int(row[split+1]), int(row[split+37])
        if a <= 0 or b <= 0:
            raise ValueError('Invalid move kind')
        if a != b:
            return side, a, b
    return None


def stratify(coins, indices, permute, counts):
    """Mix at most 32 games. Decompose a remainder into powers of two."""
    start = 0
    while len(indices)-start >= 2:
        bits = min(MAX_GROUP, len(indices)-start).bit_length()-1
        width = 1 << bits
        strata = list(range(width))
        permute(strata)
        shift = BITS-bits
        mask = (1 << shift)-1
        for pos, upper in zip(indices[start:start+width], strata, strict=True):
            coins[pos] = (upper << shift) | (coins[pos] & mask)
        counts[width] += width
        start += width


def _coins(draws, size):
    if (draws.shape != (size,) or draws.dtype != np.float32
            or not np.all((draws >= 0) & (draws < 1))):
        raise ValueError('Expected one float32 uniform per row')
    coins = (draws*SIZE).astype(np.uint32)
    if not np.array_equal(draws, coins.astype(np.float32)*(1./SIZE)):
        raise ValueError('Expected 24-bit uniform draws')
    return coins


class DrawBook:
    """One rollout. Fresh permutation randomness, separate from each seat."""

    def __init__(self, policy_seed, deal_seed):
        self.rng = random.Random(json.dumps(['strata-v1', policy_seed, deal_seed]))
        self.used = defaultdict(lambda: array('I'))
        self.widths = Counter()
        self.choices = self.eligible = self.frames = 0
        self.sealed = False

    def mix(self, seats, rows, draws):
        if self.sealed or len({i for i, _ in seats}) != len(seats) or len(draws) != len(seats):
            raise ValueError('One draw per game in a fresh frame')
        coins = _coins(draws, len(seats))
        groups = defaultdict(list)
        choices = eligible = 0
        for index, ((i, side), row) in enumerate(zip(seats, rows, strict=True)):
            if side not in ('corp', 'runner') or i < 0:
                raise ValueError('Bad seat')
            signature_id = signature(side, row)
            choices += int(row[1]) > 1
            if signature_id:
                groups[signature_id].append(index)
                eligible += 1
        self.choices += choices
        self.eligible += eligible
        for members in groups.values():
            stratify(coins, members, self.rng.shuffle, self.widths)
        for seat, coin in zip(seats, coins, strict=True):
            self.used[seat].append(int(coin))
        self.frames += 1
        return coins.astype(np.float32)*(1./SIZE)

    def seal(self):
        self.sealed = True
        digest = sha256()
        for seat, coins in sorted(self.used.items()):
            digest.update(json.dumps([*seat, len(coins)]).encode())
            digest.update(np.asarray(coins, dtype='<u4').tobytes())
        return dict(frames=self.frames, choices=self.choices, eligible=self.eligible,
                    grouped=sum(self.widths.values()), widths=dict(self.widths), digest=digest.hexdigest())

    def retry(self, ordinals):
        """A new subset can repair an earlier retry. Always start at its origin."""
        ordinals = tuple(ordinals)
        if (not self.sealed or len(set(ordinals)) != len(ordinals)
                or not set(ordinals) <= {game for game, _ in self.used}):
            raise ValueError('Expected sealed primary and unique subset')
        counts = Counter()

        def replay(seats, rows, draws):
            _coins(draws, len(seats))
            if len(rows) != len(seats) or any(
                    not 0 <= game < len(ordinals) or side not in ('corp', 'runner') for game, side in seats):
                raise ValueError('Invalid repair rows')
            result = draws.copy()
            for j, ((game, side), _) in enumerate(zip(seats, rows, strict=True)):
                seat = ordinals[game], side
                pos = counts[seat]
                if pos < len(self.used.get(seat, ())):
                    result[j] = self.used[seat][pos]*(1./SIZE)
                # For a longer repaired history, the caller has advanced the
                # original independent seat generator for every move as usual.
                counts[seat] += 1
            return result
        return replay
