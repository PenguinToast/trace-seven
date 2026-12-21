"""E1153. Opt in around ONE stock_gate.primary call in an isolated CUDA trial.

Use with install(router_library, verify=True) as evidence. Keep its ordinary
upload receipt and record evidence separately after the context exits. The
default also submits the dense graph on the same input and requires exact
live outputs before advancing memory. Disable that check explicitly for
timing. No changes to the sampler, repair path, or learning graph.
"""
from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
from time import perf_counter, perf_counter_ns
from unittest.mock import patch

import torch

from actor_receive import drift, graph, incoming
from actor_route import Router
from compact_packet import Compact, require
from inference import RolloutGraphs, bucket
import stock_upload as stock


ROUTER = '4a693f4581cfe3b5902aeb84fd3510b3a797d9add22910a38bdc661decde4845'
STOCK = stock.Primary


def _router(library):
    path = Path(library).resolve(strict=True)
    require(sha256(path.read_bytes()).hexdigest() == ROUTER
            and graph.digest(Path(graph.model.__file__)) == drift.MODEL
            and graph.digest(Path(graph.__file__)) == drift.BENCH,
            'Expected E1149 router and frozen policy')
    return Router(path, pinned=True)


class _Index:
    """Plan from the exact descriptors before Hook.stage rebases retirements."""
    def __init__(self, index, router):
        self.index, self.buf, self.router = index, index.buf, router
        self.route = None
        self.ns = 0

    def rows(self, header, body):
        rows = self.index.rows(header, body)
        self.route = None
        if len(rows) > 32:
            start = perf_counter_ns()
            self.route = self.router.route(body, rows)
            self.ns += perf_counter_ns()-start
        return rows


class _Capture(RolloutGraphs):
    """Share stock input addresses only. Route maps and graph outputs are private."""
    def __init__(self, net, static, route):
        super().__init__(net, True, compact=True)
        self.static = static
        self.maps = tuple(torch.empty_like(x, device=net.device) for x in route[1:])
        self.run = incoming(graph.forward)
        self.capture = None

    def _forward(self, inputs, *, capture=False):
        return self.run(self.net, inputs, graph.gather(inputs[1], *self.maps))

    def upload(self, net, static, route):
        require(net is self.net and static is self.static, 'Replaced actor buffers')
        for gpu, cpu in zip(self.maps, route[1:], strict=True):
            gpu.copy_(cpu, non_blocking=True)

    def replay(self):
        if self.capture is None:
            # A previous dynamic fallback can leave a catalogue cached.
            # Every recording must embed the current-weight computation.
            self.net._catalog = None
            self.capture = self._capture(self.static)
        _, program, result = self.capture
        program.replay()
        return result


def _check(dense, candidate, actions, rows):
    report = graph.compare((dense, candidate), actions, rows)
    require(not any(report['max_abs']) and not report['changed_top']
            and not report['belief_max_abs'], 'Routed policy outputs diverged')


def _forward(primary, base, verify, stats):
    class Actor(base):
        @torch.inference_mode()
        def step(self, batch, *, bf16):
            start = perf_counter()
            route = primary.index.route
            graphs = self.graphs
            # The first call always validates and binds the original actor.
            # Leave cold, narrow, oversize, full or over-capacity frames dense.
            if route is None or primary.actor is None or route[0] not in graphs.entries:
                return super().step(batch, bf16=bf16)
            require(primary.actor is self and bf16 and not self.model.training
                    and self.model is graphs.net and self.model._index_mode == 'dense'
                    and self.model.linked and self.model.relation is None,
                    'Expected the same compact v2 actor')
            n, b, a = primary.consume(batch)
            key = route[0]
            require(n > 32 and key == bucket(n, b, a, compact=True), 'Mismatched actor route')
            static, dense, reference = graphs.entries[key]
            if key not in primary.layouts:
                primary.layouts[key] = Compact(key, self._history, static=static)
            layout = primary.layouts[key]
            require(layout.static is static and layout.history is self._history, 'Changed actor history')
            # Lifetime matches the pilot, including in-place PPO updates.
            # Per-play memory, descriptors and pinned buffers stay on primary.
            if not hasattr(graphs, '_routes'):
                graphs._routes = {}
            if key not in graphs._routes:
                graphs._routes[key] = _Capture(self.model, static, route)
                stats['captures'] += 1
            actor = graphs._routes[key]
            packet = primary.hook.packet
            layout.upload(packet, n, b, a)
            layout.scatter()
            actor.upload(self.model, static, route)
            size = sum(x.nbytes for x in route[1:])
            primary.indexed += n
            primary.payload += packet.numel()
            self.upload_bytes += packet.numel()+size
            self.shape = n, b, a
            ready = perf_counter()
            self.pack_s += ready-start
            result = actor.replay()
            if verify:
                dense.replay()
                _check(reference, result, static[2], n)
                stats['checked'] += 1
            stats['calls'] += 1
            stats['rows'] += n
            stats['bytes'] += size
            graphs.replays += 1
            logits, values, _, after = result
            self._history.index_copy_(0, layout.index[:n], after[:n])
            return logits[:n, :a], values[:n], static[-1][:n], ready
    return Actor


@contextmanager
def install(library, *, verify=True):
    """Requires a blocking actor. One query per frame releases all pinned buffers."""
    require(type(verify) is bool and stock.Primary is STOCK, 'Nested or invalid routing trial')
    router = _router(library)
    stats = dict(calls=0, rows=0, captures=0, checked=0, bytes=0)
    active = None

    class Primary(STOCK):
        def __init__(self, decoder):
            nonlocal active
            require(active is None, 'Multiple primaries in one routing trial')
            super().__init__(decoder)
            active = self.index = _Index(self.index, router)

        def forward(self, base):
            return _forward(self, super().forward(base), verify, stats)

        def finish(self):
            proof = super().finish()
            require(0 < stats['calls'] <= self.frames and stats['rows'] <= self.indexed
                    and stats['checked'] == (stats['calls'] if verify else 0)
                    and self.payload + stats['bytes'] <= proof['upload_bytes'],
                    'Incomplete routed inference')
            stats.update(route_ns=self.index.ns, dense_calls=self.frames-stats['calls'],
                         dense_rows=self.rows-stats['rows'])
            return proof

    try:
        with patch.object(stock, 'Primary', Primary):
            yield stats
        require('route_ns' in stats, 'No complete primary in routing trial')
    finally:
        # Both temporary classes can live until cyclic garbage collection.
        # Release pinned CPU staging now, even on a rejected verification.
        if active is not None:
            active.route = active.router = None
        active = router = None
