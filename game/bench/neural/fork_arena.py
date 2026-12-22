"""E1361. Collect one alternate Runner opening on the actual packed arena path.

Pass the SAME recorder as sample_observer to the primary and every retry.
Call verified only with the independent final report, after all retirements.
Use the result with fork_batch.supplement and align before fork_update.stage.
A failed primary, repair or verification invalidates the entire recorder.
"""
from hashlib import sha256

import numpy as np

from checkpoint_window import require
from fork_history import History
import fork_surrogate
import native_audit


class Recorder:
    def __init__(self, games, learner, update, **settings):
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
                row = np.frombuffer(item['row'], dtype='<i2')
                h.append(i, len(driver.trace[j]), row, action, scores[:row[1]], float(scores[width]),
                         driver.hashes[j], memory._history[2*j:2*j+2])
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
        live = dict(ends=ends, trace=sim.trace, digests=sim.digests)
        live['data'] = h.finish(live)
        return live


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
