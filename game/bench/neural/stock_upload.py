"""Indexed actor input with the sealed worker's existing rollout graphs.

Keep one unmodified stock capture per shape and fresh history for every
play call. Driver and Forward are scoped together to one all-net primary.
Pass the actual entry point's globals, including when launched under runpy.
"""
from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
from time import perf_counter
from unittest.mock import patch

import torch

from compact_packet import Compact, Hook, Index, require
from inference import bucket
import native_forward


LINUX = '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
WINDOWS = '40e2c3c5345b3fc9335a6cdecd901dbd1bd18098f424e1c5d5d6bd184ca3f210'


class Primary:
    def __init__(self, library):
        library = Path(library).resolve(strict=True)
        expected = WINDOWS if library.suffix == '.dll' else LINUX
        require(sha256(library.read_bytes()).hexdigest() == expected, 'Unexpected descriptor decoder')
        self.index = Index(library, 432, 384)
        self.hook = self.pending = self.actor = None
        self.layouts = {}
        self.frames = self.rows = self.cold = self.dynamic = self.indexed = self.payload = 0

    def requests(self, driver, header, body, n):
        require(driver.shadow and driver.forced_passes and driver.defer_hashes
                and driver.on_frame is None and not driver.keep_frame and driver.registrations is None
                and driver.width == 384 and len(driver.jobs) == 432 and self.pending is None,
                'Expected one primary shadow frame')
        if self.hook is None:
            require(all(j['corp'] == j['runner'] == 'net' for j in driver.jobs), 'Wrong actor')
            self.hook = Hook(self.index, driver, pinned=True)
        require(driver is self.hook.driver, 'Driver changed during primary')
        self.hook.stage(header, body)
        # Keep the very same memoryviews that the independent audit hashes.
        self.pending = [dict(i=i, side=('corp', 'runner')[self.index.buf[k, 1]], pilot='net', row=row)
                        for k, (i, row) in enumerate(driver._unhashed)]
        require(len(self.pending) == n, 'Lost observation')
        # Arena concatenates batches, so retain a separate immutable order.
        return list(self.pending)

    def consume(self, batch):
        require(self.pending and len(self.pending) == len(batch)
                and all(x is y for x, y in zip(self.pending, batch, strict=True)), 'Reordered frame')
        self.pending = None
        n, b, a, _, _ = self.hook.stats
        self.frames += 1
        self.rows += n
        return n, b, a

    def forward(self, base):
        primary = self

        class Actor(base):
            @torch.inference_mode()
            def step(self, batch, *, bf16):
                start = perf_counter()
                graphs = self.graphs
                if primary.actor is None:
                    require(self.optimized and self.games == 432 and graphs.compact and not graphs.lean
                            and self.model is graphs.net and graphs.bf16 and self._history.shape == (864, 192)
                            and self.model.spec['dimensions'] == dict(state=48, board=32, actions=36)
                            and self.model.spec['profile'] == 'manual-compact-9-pass', 'Unexpected actor')
                    primary.actor = self
                require(bf16 and not self.model.training and primary.actor is self, 'Unmatched inference')
                n, b, a = primary.consume(batch)
                key = bucket(n, b, a, compact=True)
                # First occurrence lets the stock path create exactly its
                # usual capture. Dynamic and OOM routes also stay unchanged.
                if key not in graphs.entries:
                    if key is None or key in graphs.oom:
                        primary.dynamic += n
                    else:
                        primary.cold += n
                    return super().step(batch, bf16=bf16)
                static, graph, output = graphs.entries[key]
                if key not in primary.layouts:
                    primary.layouts[key] = Compact(key, self._history, static=static)
                layout = primary.layouts[key]
                require(layout.static is static and layout.history is self._history, 'Replaced graph buffers')
                packet = primary.hook.packet
                layout.upload(packet, n, b, a)
                layout.scatter()
                primary.indexed += n
                primary.payload += packet.numel()
                self.upload_bytes += packet.numel()
                self.shape = n, b, a
                ready = perf_counter()
                self.pack_s += ready-start
                graph.replay()
                graphs.replays += 1
                logits, values, _, after = output
                self._history.index_copy_(0, layout.index[:n], after[:n])
                return logits[:n, :a], values[:n], static[-1][:n], ready

        return Actor

    def driver(self, base):
        primary = self

        class Driver(base):
            def _requests(self, header, body, offset, n):
                if not n:
                    return super()._requests(header, body, offset, n)
                return primary.requests(self, header, body, n)

        return Driver

    def finish(self):
        require(self.pending is None and self.actor is not None and self.hook is not None
                and self.indexed + self.cold + self.dynamic == self.rows > 0
                and sum(map(len, self.hook.driver.trace)) == self.rows, 'Incomplete actor receipt')
        return dict(frames=self.frames, rows=self.rows, cold=self.cold, dynamic=self.dynamic,
                    indexed=self.indexed, indexed_bytes=self.payload, upload_bytes=self.actor.upload_bytes)


@contextmanager
def upload(runtime, library):
    """Install only around a single primary play. Never span a recovery."""
    primary = Primary(library)
    driver = runtime['Driver']
    with patch.object(native_forward, 'Forward', primary.forward(native_forward.Forward)):
        runtime['Driver'] = primary.driver(driver)
        try:
            yield primary
        finally:
            runtime['Driver'] = driver
            # Release per-rollout staging, including cycles through the two
            # temporary classes, before handing this device back to PPO.
            primary.layouts.clear()
            primary.hook = primary.actor = primary.pending = None
