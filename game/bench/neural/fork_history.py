"""E1348. Bounded live evidence for one two-round Runner fork per deal.

At T=1 ordinary self-play, after Forward.step and driver.drain_hashes but
before driver.send, append each unpicked inference row in deal order.
Pass the actual arena._sample legal logp slice, signed acting forecast,
driver.hashes[i], and policy._history[2*i:2*i+2] AFTER this observation.
Use original deal IDs, including on retries. No logits are reconstructed.

After independent live verification set live['data'] = history.finish(live)
for fork_batch.supplement and Capture.align. A repair needs a fresh capture.
The audit binds observations/actions/outcomes, not the network readback.
No shadow choice, result or future value goes to the ordinary actor.
"""
from hashlib import sha256
from random import Random

import numpy as np
import torch

from checkpoint_window import require
import fork_coupling as coupling
from fork_surrogate import branch
from plan_features import main_menu


def target(learner, update, deal):
    return 2 + Random(f'E1348/round/{learner!r}/{update}/{deal}').randrange(6)


def _record(clocks, menus):
    # Same races as Coupling.record, using only addresses computed in flight.
    # Bound the temporary padded CDF matrix even with one very wide menu.
    for start in range(0, len(menus), 32):
        group = menus[start:start+32]
        p = coupling.masses([logp for _, _, logp in group])
        chosen = np.asarray([action for _, action, _ in group])
        draws = coupling.conditional(p, chosen, clocks.rng)
        for ((key, labels), _, _), times in zip(group, draws, strict=True):
            clocks.times[key] = dict(zip(labels, times[:len(labels)], strict=True))


class History:
    """Retain one memory pair and at most max_options continuation moves per deal.

    Bound applies to the sum of legal menu widths, across both seats. Never
    silently omit a difficult game. Discard the rollout on any exception.
    """
    def __init__(self, games, learner, update, *, width=192, max_options=4096, single_only=False):
        require(all(type(x) is int and x > 0 for x in (games, width, max_options))
                and type(learner) in (int, str) and type(update) is int and update >= 0,
                'Invalid live batch')
        require(type(single_only) is bool, 'Unknown supervision mode')
        self.single_only = single_only
        self.width, self.max_options = width, max_options
        self.keys = [f'{learner!r}/{update}/{i}' for i in range(games)]
        self.rounds = [target(learner, update, i) for i in range(games)]
        self.ticks = [0]*games
        self.options = [0]*games
        self.digests = [sha256() for _ in self.keys]
        self.actions = [sha256() for _ in self.keys]
        self.menus = [[] for _ in self.keys]
        self.data = [{} for _ in self.keys]
        self.closed = False

    def append(self, i, tick, row, action, logp, value, observed, after):
        require(not self.closed and 0 <= i < len(self.data) and tick == self.ticks[i],
                'Late or misordered history')
        n, a = map(int, row[:2])
        require(row.dtype == np.dtype('<i2') and row.ndim == 1 and row.flags.c_contiguous
                and n > 0 and a > 0 and len(row) == 52+n*33+a*36 and row[4] in (0, 1)
                and row[2] == -1 and row[3] == 0 and (row[-n:] == -1).all()
                and type(action) is int and 0 <= action < a, 'Invalid or labeled inference')
        # Rehash the exact evidence without keeping any observed boards or trace.
        digest = self.digests[i]
        digest.update(row.nbytes.to_bytes(4, 'little'))
        digest.update(row)
        root = self.data[i]
        if a > 1 and 'future' not in root:
            turn = int(row[6])
            if not root:
                if turn >= self.rounds[i] and main_menu(row[4:52]):
                    require(len(logp) == a and -1 <= value <= 1, 'Wrong opening')
                    pair = branch(logp, action, Random(f'E1348/extra/{self.keys[i]}'))
                    if pair is not None:
                        require(observed.digest() == digest.digest(), 'Wrong prefix or memory')
                        root.update(tick=tick, turn=turn, pair=pair, before=float(value),
                                    prefix=digest.hexdigest())
                        if not self.single_only:
                            require(after.shape == (2, self.width) and after.dtype == torch.float32,
                                    'Wrong prefix or memory')
                            seed = Random(f'E1348/clocks/{self.keys[i]}').getrandbits(128)
                            root.update(observed=digest.copy(), after=after.detach().clone(),
                                        clocks=coupling.Coupling(np.random.default_rng(seed)))
            elif turn >= root['turn']+2 and main_menu(row[4:52]):
                require(-1 <= value <= 1, 'Invalid bootstrap')
                root.update(future=float(value), bootstrap=tick)
            elif not self.single_only:
                require(len(logp) == a and self.options[i]+a <= self.max_options,
                        'Invalid or over-budget continuation')
                address = coupling.address(row, root['clocks'].live)
                self.menus[i].append((address, action, logp.copy()))
                self.options[i] += a
        move = action.to_bytes(4, 'little')
        digest.update(move)
        self.actions[i].update(move)
        self.ticks[i] += 1

    def finish(self, live):
        """Bind to a complete verified batch exactly once. No provisional outputs."""
        require(not self.closed, 'History already consumed')
        self.closed = True
        memories = []
        for i, (root, trace, digest, end) in enumerate(zip(
                self.data, live['trace'], live['digests'], live['ends'], strict=True)):
            require(self.ticks[i] == len(trace) > 0 and end['i'] == i
                    and end['winner'] in ('corp', 'runner')
                    and self.digests[i].hexdigest() == digest
                    and self.actions[i].digest() == sha256(np.asarray(trace, dtype='<u4')).digest(),
                    'Changed or unverified live history')
            if root:
                root.setdefault('future', 1. if end['winner'] == 'runner' else -1.)
                if not self.single_only:
                    memories.append(root['after'])
                    _record(root['clocks'], self.menus[i])
                    self.menus[i].clear()
        require(not memories or torch.isfinite(torch.stack(memories)).all(), 'Invalid memory')
        return self.data
