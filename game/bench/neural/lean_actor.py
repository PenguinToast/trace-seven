"""Optional frozen catalogue and unused-head removal for E470's ordered actor.

Inject only native.py in a private copy of E470. Supply --lean-actor in
addition to --ordered-actor --queued-ppo on the treatment. The two existing
RolloutGraphs instances own distinct stable tables. Overflow still uses the
original full-width eager calculation, without the auxiliary head.
"""
from hashlib import sha256

import ordered_actor


ORIGINAL = '123b315ceaf11bf0bd807307f979503318b2f479ebc109be944bf2f5bcd92f14'


def _require(ok, reason):
    if not ok:
        raise ValueError('Lean actor: ' + reason)


def inject(name, data):
    _require(name == 'native.py' and sha256(data).hexdigest() == ORIGINAL, 'expected E470 native.py')
    edits = (
        ("    p.add_argument('--ordered-actor',",
         """    p.add_argument('--lean-actor', action='store_true', default=argparse.SUPPRESS)
    p.add_argument('--ordered-actor',"""),
        ("    if getattr(args, 'ordered_actor', False):\n        from ordered_actor import attach",
         """    if getattr(args, 'lean_actor', False):
        from lean_actor import attach
        actor = attach(graphs, args, teacher_free)
    elif getattr(args, 'ordered_actor', False):
        from ordered_actor import attach"""),
        ('dict(ordered_submit=submission, ordered_actor=actor_proof,',
         """dict(lean_actor=getattr(actor, 'coverage', None),
                              ordered_submit=submission, ordered_actor=actor_proof,"""),
    )
    text = data.decode()
    for old, new in edits:
        _require(text.count(old) == 1, 'missing insertion in ' + name)
        text = text.replace(old, new)
    compile(text, name, 'exec')
    return text.encode()


def verify(proof, coverage):
    """Check treatment coverage against E470's separately verified actor ledger."""
    def counts(row, length):
        return type(row) is list and len(row) == length and all(type(n) is int and n >= 0 for n in row)

    _require(type(proof) is dict and counts(proof.get('frames'), 3)
             and type(coverage) is dict and coverage.keys() == {'leases', 'refreshes'}
             and counts(coverage['refreshes'], 2), 'missing lean or ordered proof')
    leases = coverage['leases']
    # One primary, then at most one retry for unsupported paths and one for
    # disputed games. Each graph set refreshes on its first use per lease.
    _require(type(leases) is list and 1 <= len(leases) <= 3 and all(counts(row, 3) for row in leases)
             and all(sum(row) for row in leases[1:]) and sum(proof['frames']) > 0
             and [sum(col) for col in zip(*leases)] == proof['frames']
             and [sum(row[i] > 0 for row in leases) for i in (0, 1)] == coverage['refreshes'],
             'incorrect dispatch or catalogue coverage')
    return coverage


def _binding(tensor):
    return (id(tensor), tensor.data_ptr(), tensor.shape, tensor.stride(), tensor.dtype, tensor.device)


class Session(ordered_actor.Session):
    """Keep graph storage for the process and catalogue validity for one play call."""

    def __init__(self, stock, fast):
        from inference import RolloutGraphs
        _require(stock is not fast and all(
            isinstance(g, RolloutGraphs) and g.net is stock.net and g.compact and g.bf16 and not g.lean
            and not g.entries and not g.oom and not g.replays and not g.fallback
            and g._cards is None and g._card_versions is None for g in (stock, fast)),
            'expected two fresh E470 graph sets')
        super().__init__(stock, fast)
        self._sources = tuple(_binding(t) for t in self._weights())
        self._tables = [None, None]
        self._active = self.coverage = None
        self._leases = []
        self._refreshes = [0, 0]
        stock.lean = fast.lean = True

    def _weights(self):
        return (*self.net.parameters(), *self.net.buffers())

    def _versions(self):
        weights = self._weights()
        _require(tuple(_binding(t) for t in weights) == self._sources
                 and all(not t.is_inference() for t in weights), 'model storage changed or unversioned')
        return tuple(t._version for t in weights)

    def _totals(self):
        return self.fast.replays, self.stock.replays, self.stock.fallback

    def _check_tables(self):
        for i, graph in enumerate((self.fast, self.stock)):
            _require(graph.lean and graph.net is self.net and graph.compact and graph.bf16
                     and (self._tables[i] is None or graph._cards is not None
                          and _binding(graph._cards) == self._tables[i]), 'changed graph or catalogue storage')

    def _close(self):
        before, versions = self._active
        _require(versions == self._versions(), 'weights changed during play')
        self._check_tables()
        frames = [end-start for end, start in zip(self._totals(), before, strict=True)]
        current = tuple((id(t), t._version) for t in (self.net.design.weight, self.net.text.weight, self.net.prints))
        for i, graph in enumerate((self.fast, self.stock)):
            # Opening the lease cleared both version markers. Only a fresh
            # projection can bind the current weights to a graph's table.
            if graph._card_versions is not None:
                _require(graph._card_versions == current and graph._cards is not None, 'stale catalogue')
                self._tables[i] = _binding(graph._cards)
                self._refreshes[i] += 1
            _require(bool(frames[i]) == (graph._card_versions is not None), 'missing catalogue refresh')
        self._leases.append(frames)
        self._active = None

    def actor(self, jobs):
        if self._active is not None:
            self._close()
        self._check_tables()
        # In-place copies through .data can bypass tensor version tracking.
        # Always refresh after an update and again before a fresh repair.
        for graph in (self.fast, self.stock):
            graph.invalidate_catalog()
        self.coverage = None
        self._active = self._totals(), self._versions()
        return super().actor(jobs)

    def finish(self, traces, replayed):
        _require(self._active is not None, 'no active actor')
        self._close()
        _require(bool(replayed) == (len(self._leases) > 1), 'missing or unexpected retry')
        proof = super().finish(traces, replayed)
        self.coverage = verify(proof, dict(leases=self._leases, refreshes=self._refreshes))
        self._leases, self._refreshes = [], [0, 0]
        return proof


def attach(graphs, args, teacher_free):
    _require(all(getattr(args, k, False) is True for k in ('lean_actor', 'ordered_actor', 'queued_ppo'))
             and not getattr(args, 'joint_recovery', False), 'requires E470 combined training')
    # Validate the entire original E470 configuration before opting in.
    original = ordered_actor.attach(graphs, args, teacher_free)
    graphs['net'] = Session(original.stock, original.fast)
    return graphs['net']
