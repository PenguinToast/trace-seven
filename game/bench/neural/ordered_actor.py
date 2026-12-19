"""Offline E442 actor adapter for private E428 compact-9 workers.

Inject both ORIGINAL files, applying ordered_submit first if used. Stage
DEPENDENCIES unchanged. Only treatment children receive --ordered-actor.
The operator checks verify(marker['log'], enabled) after each update.
"""
from hashlib import sha256
import math
from struct import Struct


ORIGINAL = {
    'arena.py': 'aea345027a041a9cb2f6ba09296583b6311a41c7530e125829c0722bca2edd81',
    'native.py': '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2',
}
SUBMITTED = 'e491cbd16b5a583724c6cc9dd695f3f7143874c07411eb7cec3665b9982f6491'
DEPENDENCIES = {
    'actor_speed.py': '4dc38847b9f58d5ecde250b500fc84927ed9a779e5e7137dd3ff4006f7b85195',
    'actor_compact.py': '711f69ef5c84bb56dc21f38765fce0082a6fa217a034acbb6f521782d8c963cc',
    'inference.py': '1f7e92fa7db2699372b9e4250973591f4c0b1061a8f916fd991ce083652693a4',
    'native_forward.py': 'b29d24cbeb47cfbd8d674c1272f5f193acca162fb7bb272354cb6685dec8a469',
    'model.py': '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb',
    'link_reduce.py': 'f31280ff33892efb82d59a7f12f3af94600ed351177e541225d1a7b7367eb4d3',
}


def require(ok, reason):
    if not ok:
        raise ValueError('Ordered actor: '+reason)


def inject(name, data):
    digest = sha256(data).hexdigest()
    require(digest == ORIGINAL.get(name) or name == 'native.py' and digest == SUBMITTED,
            'expected E428 source or exact ordered_submit adapter')
    edits = {
        'arena.py': (
            ('        if early_frame is None:\n            memory = Forward(',
             """        if graphs and hasattr(graphs['net'], 'actor'):
            memory = graphs['net'].actor(jobs)
        elif early_frame is None:
            memory = Forward("""),),
        'native.py': (
            ("    p.add_argument('--compact-graphs',",
             """    p.add_argument('--ordered-actor', action='store_true', default=argparse.SUPPRESS)
    p.add_argument('--compact-graphs',"""),
            ('    source_hash = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest() if args.checkpoint else None',
             """    actor = None
    if getattr(args, 'ordered_actor', False):
        from ordered_actor import attach
        actor = attach(graphs, args, teacher_free)
    source_hash = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest() if args.checkpoint else None"""),
            ('        if graphs:\n            graph = graphs[\'net\']',
             """        actor_proof = actor.finish(sim.trace, checked['replayed']) if actor else None
        if graphs:
            graph = graphs['net']"""),
            ('ordered_ppo=coverage, total_s=total,',
             'ordered_actor=actor_proof, ordered_ppo=coverage, total_s=total,')),
    }
    text = data.decode()
    for before, after in edits[name]:
        require(text.count(before) == 1, 'missing insertion in '+name)
        text = text.replace(before, after)
    compile(text, name, 'exec')
    return text.encode()


ROUTES = ('ordered', 'wide', 'dynamic')
_COUNT = Struct('<h')


class Ledger:
    """Local IDs restart on retry. Replace precisely those original games."""
    def __init__(self):
        self.games = {}
        self.replaced = set()
        self.frames = [0]*3
        self.discarded = [0, 0]
        self.guard = 0.

    def begin(self, jobs):
        ids = [job['index'] for job in jobs]
        require(ids and len(set(ids)) == len(ids), 'duplicate driver IDs')
        if self.games:
            require(set(ids) <= self.games.keys() and not self.replaced.intersection(ids), 'wrong recovery')
            for i in ids:
                old = self.games[i]
                self.discarded[0] += sum(old[::2])
                self.discarded[1] += sum(old[1::2])
            self.replaced.update(ids)
        else:
            require(ids == list(range(len(ids))), 'expected primary game order')
        local = [[0]*6 for _ in ids]
        self.games.update(zip(ids, local, strict=True))
        return local

    def record(self, local, batch, route, guard):
        self.frames[route] += 1
        self.guard += guard
        for item in batch:
            row = local[item['i']]
            row[2*route] += 1
            row[2*route+1] += _COUNT.unpack_from(item['row'], 2)[0] > 1

    def finish(self, traces, replayed):
        require(sorted(self.replaced) == replayed and len(self.games) == len(traces)
                and all(sum(self.games[i][::2]) == len(tape) > 0 for i, tape in enumerate(traces)),
                'missing accepted actor rows')
        totals = list(map(sum, zip(*self.games.values())))
        return dict(frames=self.frames, discarded=self.discarded, guard_s=self.guard,
                    **{name: totals[2*i:2*i+2] for i, name in enumerate(ROUTES)})


class Session:
    """Share only graph captures between driver calls. Histories remain private."""
    def __init__(self, stock, fast):
        self.stock, self.fast = stock, fast
        self.net, self.bf16 = stock.net, stock.bf16
        self.previous = [0, 0, 0]
        self.ledger = Ledger()

    @property
    def entries(self):
        return (*self.stock.entries, *self.fast.entries)

    @property
    def oom(self):
        return (*self.stock.oom, *self.fast.oom)

    @property
    def replays(self):
        return self.stock.replays + self.fast.replays

    @property
    def fallback(self):
        return self.stock.fallback + self.fast.fallback

    def actor(self, jobs):
        from actor_speed import OrderedForward, bucket
        ledger = self.ledger
        local = ledger.begin(jobs)

        class Counted(OrderedForward):
            def step(self, batch, *, bf16):
                guard = self.stats['guard_s']
                result = super().step(batch, bf16=bf16)
                route = 0 if self.ordered else (1 if bucket(*self.shape, compact=True) else 2)
                ledger.record(local, batch, route, self.stats['guard_s']-guard)
                return result

        actor = Counted(self.net, len(jobs))
        actor.stock, actor.fast = self.stock, self.fast
        return actor

    def finish(self, traces, replayed):
        proof = self.ledger.finish(traces, replayed)
        totals = [self.fast.replays, self.stock.replays, self.fallback]
        require(not self.oom and not self.fast.fallback and
                [a-b for a, b in zip(totals, self.previous)] == proof['frames'],
                'graph fallback or replay count mismatch')
        proof['before'] = self.previous
        self.previous = totals
        self.ledger = Ledger()
        return proof


def attach(graphs, args, teacher_free):
    import actor_speed
    require(teacher_free is True and graphs and set(graphs) == {'net'} and args.epochs == 2
            and args.device == 'cuda' and args.compact_graphs and args.bf16 and args.packed_rollout
            and args.forced_passes and args.current_links and args.audit_workers > 0
            and args.stream_audit and args.repair_mismatches and not args.reference
            and not any(getattr(args, k, False) for k in ('split_cohorts', 'pipeline', 'early_frame')),
            'requires E428 packed audited Scratch')
    stock = graphs['net']
    require(stock.net.spec['profile'] == 'manual-compact-9-pass' and stock.net.width == 192
            and stock.net.relation is None and stock.compact and stock.bf16 and not stock.lean
            and not stock.entries and not stock.oom, 'unexpected model or existing graphs')
    graphs['net'] = Session(stock, actor_speed._graphs(stock.net))
    return graphs['net']


def verify(log, enabled):
    import ordered_learner
    coverage = ordered_learner.verify(log)
    require(type(enabled) is bool and 'ordered_actor' in log[-1]
            and not any('ordered_actor' in item for item in log[:-1]), 'missing or duplicate receipt')
    proof = log[-1]['ordered_actor']
    if not enabled:
        require(proof is None, 'changed control')
        return None
    audit, graphs, rollout = log[:3]
    require(len(log) == 6 and audit['verified'] == rollout['games'] and audit['streamed'] is True
            and rollout['teacher_free'] is True and graphs['oom'] == 0 and type(proof) is dict
            and proof.keys() == {*ROUTES, 'frames', 'before', 'guard_s', 'discarded'}
            and math.isfinite(proof['guard_s']) and proof['guard_s'] > 0, 'invalid actor receipt')
    for k in (*ROUTES, 'discarded', 'before', 'frames'):
        values = proof[k]
        require(type(values) is list and all(type(v) is int and v >= 0 for v in values)
                and (len(values) == 3 if k in ('before', 'frames') else
                     len(values) == 2 and values[0] >= values[1]), 'invalid route counts')
    totals = [a+b for a, b in zip(proof['frames'], proof['before'])]
    require(sum(totals[:2]) == graphs['replays'] and totals[2] == graphs['dynamic']
            and (not any(proof['discarded']) or audit['replayed'])
            and all(not proof[k][0] or proof['frames'][i] for i, k in enumerate(ROUTES))
            and sum(proof[k][0] for k in ROUTES) == coverage['observations']
            and sum(proof[k][1] for k in ROUTES) == rollout['decisions'], 'incomplete actor coverage')
    return proof
