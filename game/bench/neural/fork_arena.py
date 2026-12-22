"""E1361. Collect one alternate Runner opening on the actual packed arena path.

Pass the SAME recorder as sample_observer to the primary and every retry.
Call verified only with the independent final report, after all retirements.
Use the result with fork_batch.supplement and align before fork_update.stage.
A failed primary, repair or verification invalidates the entire recorder.
"""
from hashlib import sha256
from struct import Struct

import numpy as np

from checkpoint_window import require
from fork_history import History
import fork_surrogate
import native_audit


_HEADER = Struct('<7h')


def _outside(h, i, tick, raw, action):
    """Keep hashing the full trace even where no proposal or clock can use it.

    Avoid building a NumPy board and slicing CUDA memory for every late
    observation. Other buffer formats go through the original decoder.
    """
    byte_view = (isinstance(raw, memoryview) and raw.ndim == 1 and raw.c_contiguous
                 and raw.format == 'B')
    if (type(raw) is not bytes and not byte_view) or len(raw) < 104:
        return None
    n, a, picked, result, side, _, turn = _HEADER.unpack_from(raw)
    root = h.data[i]
    if a > 1 and 'future' not in root:
        if root:
            if not h.single_only or (side == 1 and turn >= root['turn']+2):
                return None
        elif side == 1 and turn >= h.rounds[i]:
            return None
    require(not h.closed and tick == h.ticks[i] and n > 0 and a > 0 and side in (0, 1)
            and len(raw) == 2*(52+33*n+36*a) and picked == -1 and result == 0
            and raw[-2*n:] == b'\xff\xff'*n and type(action) is int and 0 <= action < a,
            'Invalid observation outside fork')
    digest = h.digests[i]
    digest.update(len(raw).to_bytes(4, 'little'))
    digest.update(raw)
    move = action.to_bytes(4, 'little')
    digest.update(move)
    h.actions[i].update(move)
    h.ticks[i] += 1
    return side


class Recorder:
    def __init__(self, games, learner, update, *, sparse=False, **settings):
        self.sparse = sparse
        self.history = History(games, learner, update, **settings)
        self.runner = [0]*games
        self.replaced = set()
        self.generation = 0

    def bind(self, driver):
        """Local slots index the new memory table. Original IDs key every draw."""
        h = self.history
        ids = tuple(job['index'] for job in driver.jobs)
        require(not h.closed and ids and all(type(i) is int and 0 <= i < len(h.data) for i in ids)
                and ids == tuple(sorted(set(ids))) and len(driver.trace) == len(ids)
                and not any(driver.trace) and driver.hashes is not None and len(driver.hashes) == len(ids),
                'Invalid deployment or deal indices')
        if not self.generation:
            require(driver.shadow and ids == tuple(range(len(h.data))), 'Expected complete primary')
        else:
            require(not driver.shadow and self.replaced.isdisjoint(ids), 'Expected fresh TS repairs')
            self.replaced.update(ids)
            # Even an unchanged action prefix can have different probabilities
            # on a new batch. Never borrow either seat from a retired game.
            for i in ids:
                self.runner[i] = h.ticks[i] = h.options[i] = 0
                h.digests[i], h.actions[i] = sha256(), sha256()
                h.data[i], h.menus[i] = {}, []
        self.generation += 1
        current = self.generation

        def observe(batch, memory, output, width, moves):
            require(self.generation == current and output.shape == (len(batch), width+1+h.width),
                    'Stale or unexpected inference')
            for item, scores, action in zip(batch, output, moves, strict=True):
                j = item['i']
                i = ids[j]
                if self.sparse:
                    side = _outside(h, i, len(driver.trace[j]), item['row'], action)
                    if side is not None:
                        self.runner[i] += side
                        continue
                row = np.frombuffer(item['row'], dtype='<i2')
                h.append(i, len(driver.trace[j]), row, action, scores[:row[1]], float(scores[width]),
                         driver.hashes[j], None if h.single_only else memory._history[2*j:2*j+2])
                if row[4] == 1:
                    if h.data[i] and 'offset' not in h.data[i]:
                        h.data[i]['offset'] = self.runner[i]
                    self.runner[i] += 1
        return observe

    def verified(self, sim, ends, checked):
        h = self.history
        require(not h.closed and self.generation and checked['replayed'] == sorted(self.replaced)
                and set(checked['disputed']) <= self.replaced, 'Missing or stale repair')
        for i, (end, trace, digest, verdict) in enumerate(zip(
                ends, sim.trace, sim.digests, checked['checked'], strict=True)):
            require(end['steps'] == len(trace)+end['forced_passes'], 'Incomplete final trace')
            native_audit._verify(i, verdict, end, digest)
        live = dict(ends=ends, trace=sim.trace, digests=sim.digests, replayed=sorted(self.replaced))
        live['data'] = h.finish(live)
        return live


def single(live, sequences):
    """Use the same eligible openings without needing a simulated alternative."""
    return align(live, sequences, {i: None for i, root in enumerate(live['data']) if root})


def align(live, sequences, forecasts):
    """Select exactly the PPO rows for the accepted games, in original deal order."""
    selected = []
    for i, (corp, runner, root, end) in enumerate(zip(
            sequences[::2], sequences[1::2], live['data'], live['ends'], strict=True)):
        result = 1 if end['winner'] == 'runner' else -1
        require((corp.result, runner.result) == (-result, result), 'Wrong seat outcomes')
        if not root:
            continue
        k, pair = root['offset'], root['pair']
        require(i in forecasts and 0 <= k < len(runner.rows) and runner.rows[k][2] == pair.live
                and runner.behavior[k][:2] == (pair.old[0], root['before'])
                and fork_surrogate.target(runner, k) == root['future'], 'Unmatched opening or forecast')
        selected.append((runner, k, pair, forecasts[i]))
    require(len(selected) == len(forecasts), 'Extraneous branch forecast')
    return selected
