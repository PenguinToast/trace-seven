"""E738. Reuse the compact inference captures across primary Scratch updates.

The ordered actor's stock fallback, receipt ledger and separate recovery
histories remain in force. Only a new primary can zero the reusable table.
"""
import torch

import ordered_actor
from frame_scatter import ScatterActor, bucket
from stream_fixture import require


class Primary(ScatterActor):
    @torch.inference_mode()
    def begin(self, ledger, jobs):
        require(len(jobs) == self.games and not ledger.games, 'Wrong primary or overlapping actors')
        self.ledger = ledger
        self.local = ledger.begin(jobs)
        self._history.zero_()
        self.stats.clear()
        self.upload_bytes = 0
        self.pack_s = self.forward_s = 0.

    def step(self, batch, *, bf16):
        guard, captures = self.stats['guard_s'], self.stats['tail_calls']
        result = super().step(batch, bf16=bf16)
        if self.stats['tail_calls'] != captures:
            # Session.finish reconciles all ordered replays with the ledger.
            self.fast.replays += 1
        route = 0 if self.ordered else (1 if bucket(*self.shape, compact=True) else 2)
        self.ledger.record(self.local, batch, route, self.stats['guard_s']-guard)
        return result


class Session(ordered_actor.Session):
    primary = None

    @property
    def entries(self):
        return super().entries + (tuple(self.primary.tails) if self.primary is not None else ())

    def actor(self, jobs):
        if self.ledger.games:
            # Each TS recovery restarts local indices and uses a fresh history.
            return super().actor(jobs)
        require(len(jobs) == 432, 'Expected the matched 432-game schedule')
        if self.primary is None:
            self.primary = Primary(self.net, len(jobs), 384)
            self.primary.stock, self.primary.fast = self.stock, self.fast
        self.primary.begin(self.ledger, jobs)
        return self.primary

    def finish(self, traces, replayed):
        proof = super().finish(traces, replayed)
        actor = self.primary
        proof['scatter'] = dict(calls=actor.stats['tail_calls'], rows=actor.stats['tail_rows'],
                                graphs=len(actor.tails), bytes=actor.upload_bytes)
        actor.ledger = actor.local = None
        return proof


def attach(graphs, args, teacher_free):
    base = ordered_actor.attach(graphs, args, teacher_free)
    session = Session(base.stock, base.fast)
    graphs['net'] = session
    return session
