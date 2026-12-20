"""E802. Recurrent, frozen starting policy for regularized two-seat self-play."""
from contextlib import contextmanager
from copy import copy
from io import BytesIO
from pathlib import Path
from hashlib import sha256
from time import perf_counter

import numpy as np
import torch

from anchor_credit import charges, shifts
from dual_report import require
import paired_actor


COEFFICIENT = .03


def chronological(sequences, trajectories, sim):
    """Check the accepted inputs after any TS repairs, then interleave seats."""
    n = len(sim.trace)
    require(len(sequences) == len(trajectories) == 2*n and len(sim.digests) == n,
            'Expected complete accepted games')
    games = []
    for j in range(n):
        pair = sequences[2*j:2*j+2]
        tapes = trajectories[2*j:2*j+2]
        paired_actor._verify(pair, tapes, sim.trace[j], sim.digests[j])
        rows = [None]*len(sim.trace[j])
        for side, tape in enumerate(tapes):
            for i, (step, count) in enumerate(zip(tape, tape.prior_counts, strict=True)):
                row, chosen, _, _, menu = step
                require(row is pair[side].rows[i] and len(menu) == row[1] and menu[row[2]] == chosen,
                        'Changed recorded policy')
                # Exclude answers, terminal results and trailing labels from
                # the reference. Forward._pack ignores all four header words
                # except sizes. Preserve the original board and legal order.
                rows[i+count] = (row, menu)
        games.append(rows)
    return games


def frames(games, width):
    """Preserve Rust order, with one live step per game, even for a forced row."""
    pending = iter(enumerate(games))
    live = []
    while True:
        while len(live) < width:
            entry = next(pending, None)
            if entry is None:
                break
            j, rows = entry
            live.append((j, rows, 0))
        if not live:
            return
        yield [(j, i, *rows[i]) for j, rows, i in live]
        live = [(j, rows, i+1) for j, rows, i in live if i+1 < len(rows)]


def correct(sequences, games, costs, coefficient):
    stats = {s: dict(choices=0, changed=0, base2=0., change2=0., kl=0., sampled=0.) for s in paired_actor.SEATS}
    for j, rows in enumerate(games):
        sides = np.fromiter((r[4] for r, _ in rows), dtype=np.int8)
        active = np.fromiter((r[1] > 1 for r, _ in rows), dtype=bool)
        d, ratio = costs[j].T
        g, y = shifts(sides, active, d, ratio)
        for side, name in enumerate(paired_actor.SEATS):
            seq = sequences[2*j+side]
            own = sides == side
            use = active & own
            before = seq.advantages
            after = (before + coefficient*g[own]).astype(before.dtype)
            seq.returns = (seq.returns + coefficient*y[own]).astype(seq.returns.dtype)
            seq.advantages = after
            delta = (after-before).astype(float)
            r = stats[name]
            r['choices'] += int(use.sum())
            r['kl'] += float(d[use].sum())
            r['sampled'] += float(ratio[use].sum())
            r['base2'] += float(np.square(before[active[own]], dtype=float).sum())
            r['changed'] += int(np.count_nonzero(delta))
            r['change2'] += float(delta@delta)
    return stats


@contextmanager
def frozen(net, parent):
    """Temporarily load the reference into the addresses captured by rollout.

    Called only after all accepted actions are frozen and before staging
    PPO. No parameter object is replaced and the optimizer is untouched.
    """
    live = net.state_dict()
    mode = net.training
    require(live.keys() == parent.keys() and all(
        x.shape == parent[k].shape and x.dtype == parent[k].dtype for k, x in live.items()),
        'Mismatched reference state')
    saved = {k: x.clone() for k, x in live.items()}
    try:
        net.eval()
        for k, x in live.items():
            x.copy_(parent[k])
        yield
    finally:
        for k, x in live.items():
            x.copy_(saved[k])
        net.train(mode)
        ok = torch.stack([(x == saved[k]).all() for k, x in live.items()]).all()
        require(bool(ok), 'Failed to restore current learner')


class Anchor:
    """Private reference, updated only by the seat's own observations."""

    def __init__(self, net, fingerprint):
        self.net, self.parent = net, fingerprint
        self.weights = {k: v.clone() for k, v in net.state_dict().items()}

    @classmethod
    def restore(cls, net, boundary):
        from e769_inputs import HASHES, PARENTS
        raw = Path(boundary.source).read_bytes()
        require(boundary.start > 0 and sha256(raw).hexdigest() == boundary.initial
                and any(Path(boundary.source) == PARENTS[a] and HASHES[a] == boundary.initial for a in 'ab'),
                'Unknown frozen parent')
        state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
        require(state['metadata']['teacher_free'] is True and state['config'] == net.config
                and state['schema'] == net.spec, 'Wrong reference model')
        anchor = cls.__new__(cls)
        anchor.net, anchor.parent = net, boundary.initial
        anchor.weights = {k: x.to(net.device) for k, x in state['model'].items()}
        return anchor

    @torch.inference_mode()
    def apply(self, sequences, trajectories, sim, iteration, decisions, graphs):
        from actor_speed import OrderedForward
        require(graphs.net is self.net and not graphs.fast.lean and not graphs.stock.lean,
                'Expected unmodified ordered actor')
        # Separate counters and independent zeroed per-seat memories. Reuse
        # only the graph dictionaries and their fixed input/output buffers.
        with frozen(self.net, self.weights):
            self.actor = OrderedForward(self.net, 432)
            self.actor.fast, self.actor.stock = copy(graphs.fast), copy(graphs.stock)
            return self._apply(sequences, trajectories, sim, iteration, decisions)

    def comparisons(self, games, proof, reset):
        """Replay ordered, seat-local histories on the exact rollout captures."""
        from local_delivery import ordered
        self.actor._history.zero_()
        with ordered():
            for chunk in frames(games, 384):
                batch = [dict(i=j, side=paired_actor.SEATS[row[4]], row=memoryview(row).cast('B'))
                         for j, _, row, _ in chunk]
                prior = self.actor.step(batch, bf16=True)[0].float().log_softmax(-1).cpu().numpy()
                current = np.full_like(prior, -np.inf)
                choices = np.empty(len(chunk), dtype=np.int64)
                for t, (_, _, row, menu) in enumerate(chunk):
                    current[t, :len(menu)] = menu
                    choices[t] = row[2]
                k, d = charges(current, prior, choices)
                proof.update(prior.tobytes())
                if reset:
                    require(np.array_equal(current, prior), 'Starting policy failed reference replay')
                yield chunk, prior, k, d

    def _apply(self, sequences, trajectories, sim, iteration, decisions):
        start = perf_counter()
        games = chronological(sequences, trajectories, sim)
        require(len(games) == 432, 'Wrong anchor batch')
        cost = [np.full((len(g), 2), np.nan) for g in games]
        proof = sha256()
        for chunk, _, k, d in self.comparisons(games, proof, iteration == 0):
            for t, (j, pos, _, _) in enumerate(chunk):
                cost[j][pos] = k[t], d[t]
        stats = correct(sequences, games, cost, COEFFICIENT)
        require(sum(s['choices'] for s in stats.values()) == decisions, 'Incomplete credited choices')
        return dict(parent=self.parent, coefficient=COEFFICIENT, rows=sum(map(len, games)),
                    reference_sha256=proof.hexdigest(), seconds=perf_counter()-start, **stats)
