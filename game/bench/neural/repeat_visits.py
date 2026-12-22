"""Opt-in CPU experiment for repeated, indistinguishable compact observations.

A visit key retains the seat, public clock, previous action, history, both
lists and the full ordered legal menu. Exclude answer, outcome and belief
targets. Do not read another seat's counter or alter the recurrent input.
"""
from collections import Counter
from hashlib import blake2b

import numpy as np
import torch

from dual_report import require


VISIT = 4
MIX = .25


def key(row):
    n, m = int(row[0]), int(row[1])
    require(row.dtype == np.int16 and row.ndim == 1 and n > 0 and m > 0
            and len(row) == 52+33*n+36*m, 'Invalid compact input')
    h = blake2b(digest_size=16)
    h.update(row[:2])
    h.update(row[4:-n])
    return h.digest()


def widen(logits, flags):
    """Use the same differentiable legal mixture during rollout and PPO."""
    require(logits.ndim == 2 and len(flags) == len(logits) and logits.device.type == 'cpu',
            'Expected one flag per CPU observation')
    if not any(flags):
        return logits
    selected = torch.tensor(flags, dtype=torch.bool)
    x = logits[selected]
    legal = x.isfinite()
    require((legal.sum(1) > 1).all() and (legal | x.isneginf()).all(), 'Invalid repeated menu')
    # Add the floor before masking. Never backpropagate through log(0).
    p = x.softmax(1)*(1-MIX) + MIX/legal.sum(1,keepdim=True).to(x.dtype)
    result = logits.clone()
    result[selected] = p.log().masked_fill(~legal, -torch.inf)
    return result


class Visits:
    def __init__(self):
        self.counts = {}
        self.log = {}
        self.replayed = None

    def observe(self, seat, row):
        i, who = seat
        require(self.replayed is None and i >= 0 and who in ('corp','runner')
                and row[4] == int(who == 'runner'), 'Wrong rollout clock')
        digest = key(row)
        counts = self.counts.setdefault(seat, Counter())
        counts[digest] += 1
        flag = counts[digest] >= VISIT and int(row[1]) > 1
        self.log.setdefault(seat, []).append((digest,flag))
        return flag

    def summary(self):
        return [(i,s,len(log),sum(flags),flags.index(True) if any(flags) else None)
                for (i,s),log in sorted(self.log.items()) if any(flags := [f for _,f in log])]

    def prepare(self, sequences):
        """Reconstruct every visit from labeled tapes before shuffling recurrent blocks."""
        require(self.replayed is None and len(sequences) == len(self.log) > 0
                and len(sequences)%2 == 0, 'Wrong number of seat tapes')
        check = Visits()
        flags = {}
        for j,seq in enumerate(sequences):
            k = (j//2, ('corp','runner')[j%2])
            flags[id(seq)] = [check.observe(k,r) for r in seq.rows]
        require(len(flags) == len(sequences) and check.log == self.log, 'Visit replay mismatch')
        self.replayed = flags
        return self.transform

    def transform(self, logits, blocks, length):
        require(self.replayed is not None, 'No verified visit clock')
        flags = []
        for seq, start in blocks:
            stream = self.replayed[id(seq)]
            require(0 <= start < len(stream), 'Wrong observation block')
            selected = stream[start:start+length]
            flags.extend(selected)
            flags.extend([False]*(length-len(selected)))
        return widen(logits, flags)
