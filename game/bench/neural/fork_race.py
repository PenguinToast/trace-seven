"""E1323. Couple two continuation draws by visible decision and move identity.

Run fork_race.py SLOT DRAW on CPU from operator game/. DRAW=0 is a 24-pair
pilot on slot zero. Draw one is the primary test. A draw changes no rules,
deal seeds, histories, proposals, deadlines or frozen policy parameters.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import blake2b
from math import log
from pathlib import Path
from struct import pack
import sys
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from circuit_gate import _adapt
import opening_pairs as base
import plan_repeat as original
from span_window import _bind

LABEL = 'E1323'


def directory(folder, slot, draw):
    require(type(slot) is type(draw) is int and slot in range(4) and draw in (0, 1, 2)
            and (draw or slot == 0), 'Wrong fork assignment')
    return folder/f'fork-race-e1323-{slot}-{draw}'


def bucket(state):
    # Match only on facts that precede the current draw. Never use the
    # sampled action, future resolution, hidden world or sibling's menu.
    return tuple(int(state[k]) for k in (2, 1, 3, 4, 24, 44))


def identities(moves):
    # Piece references 2 and 3 are row offsets. They can move when a
    # different piece enters play. Retain the print, kind, destination,
    # option and visible effects. Break duplicate ties within this menu.
    copies = Counter()
    for raw in moves:
        b = raw.tobytes()
        key = b[:4] + b[8:]
        yield key + pack('<I', copies[key])
        copies[key] += 1


class Race:
    def __init__(self, seed):
        self.key = seed.encode('ascii')
        self.visits = Counter()

    def choose(self, item, logits):
        row = np.frombuffer(item['row'], dtype='<i2')
        n, a = map(int, row[:2])
        require(n > 0 and a == len(logits) > 1 and len(row) == 52 + n*33 + a*36
                and row[2] == -1 and row[3] == 0 and (row[-n:] == -1).all()
                and np.isfinite(logits).all(), 'Illegal or privileged decision')
        context = bucket(row[4:52])
        serial = self.visits[context]
        self.visits[context] += 1
        prefix = blake2b(self.key + pack('<6hI', *context, serial), digest_size=8)
        moves = row[52+32*n:-n].reshape(a, 36)
        best = -float('inf')
        for i, label in enumerate(identities(moves)):
            h = prefix.copy()
            h.update(label)
            # 52-bit centers avoid log(0) at both ends. Minimizing an
            # exponential time of rate exp(logit) samples the softmax.
            u = ((int.from_bytes(h.digest(), 'little') >> 12) + .5) * (2.0 ** -52)
            score = float(logits[i]) - log(-log(u))
            if score > best:
                best, selected = score, i
        return selected


class Streams(original.Streams):
    def rng(self, key):
        super().rng(key)  # validate game and seat and count both independent clocks
        return Race(f'{LABEL}/{self.draw}/{key}')


# The pinned E1238 collector is also used to verify the historical tapes.
# Change only its post-fork sampler, leave that file and its hash intact.
OLD = "int(np.searchsorted(cdf[j, :size-1], streams[arm][i, s].random(), side='right'))"
NEW = "streams[arm][i, s].choose(item, scores[j, :size])"
collector = SimpleNamespace(**dict(vars(base), play=_adapt(base.play, OLD, NEW)))
run = _bind(original.run, base=collector, Streams=Streams, directory=directory,
            LABEL=LABEL, __file__=__file__)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int, choices=range(4))
    cli.add_argument('draw', type=int, choices=(0, 1, 2))
    run(**vars(cli.parse_args()))
