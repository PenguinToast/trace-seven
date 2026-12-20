"""E770. Hand off the collector during the last 32 active games.

Use install() only around queue_warm.child in the opted-in child process.
The sealed duplex worker still owns admission, both memory caps, publication
and learner serialization. A released collector cannot authorize PPO.
"""
from contextlib import ExitStack, contextmanager
import json
import time
from unittest.mock import patch

import duplex_worker
from duplex_worker import _require


class EarlyGate(duplex_worker._Gate):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.windows = {}

    def event(self, name):
        # The original child calls collected on entry to Resident, after
        # native has verified, repaired and credited its final trajectories.
        # Only this notification moves. Learning still waits for saved-N.
        if name == 'collected':
            w = self.windows.get(self.index)
            _require(self.step == 2 and w and 'primary_end' in w and 'verified' not in w,
                     'Missing primary or repeated verification')
            w['verified'] = time.monotonic()
            return
        if name == 'learning':
            _require('verified' in self.windows.get(self.index, {}), 'Unverified update')
        super().event(name)

    def frame(self, remaining):
        w = self.windows[self.index]
        _require(remaining >= 0 and 'primary_end' not in w, 'Unexpected primary frame')
        if not 0 < remaining <= 32:
            return
        if self.step == 1:
            w['released_at'] = remaining
            super().event('collected')
        _require(self.step == 2 and remaining <= w['released_at'], 'Invalid tail size')
        w['tail_frames'] += 1
        w['tail_rows'] += remaining

    def play(self, original, *args, simulator, **kwargs):
        if not simulator.shadow:
            _require(self.step == 2 and simulator.reference and simulator.retry is not None
                     and 'primary_end' in self.windows.get(self.index, {})
                     and 'verified' not in self.windows[self.index], 'Unexpected repair')
            return original(*args, simulator=simulator, **kwargs)
        _require(self.step == 1 and simulator.retry is None and self.index not in self.windows,
                 'Repeated primary rollout')
        w = self.windows[self.index] = dict(released_at=0, tail_frames=0, tail_rows=0)
        # native.py is executed with runpy. Intercept the actual Manual
        # instance it passes to arena, without importing a second Driver.
        open_driver = type(simulator).__call__

        @contextmanager
        def observed(instance, *a, **kw):
            _require(instance is simulator, 'Unexpected additional simulator')
            with open_driver(instance, *a, **kw) as driver:
                _require(driver.shadow and len(driver.remaining) == 1, 'Expected one shadow driver')
                receive = driver.receive

                def decoded(worker):
                    result = receive(worker)
                    self.frame(driver.remaining[0])
                    return result

                with patch.object(driver, 'receive', decoded):
                    yield driver

        with patch.object(type(simulator), '__call__', observed):
            result = original(*args, simulator=simulator, **kwargs)
        w['primary_end'] = time.monotonic()
        if self.step == 1:  # The last frame retired every remaining game.
            super().event('collected')
        return result

    def finish(self):
        # The coordinator reads these temporary events only after clean
        # child exit. Do not alter any persistent training receipts.
        rows = [json.loads(s) for s in self.trace.read_bytes().splitlines()]
        releases = [e for e in rows if e['event'] == 'collected']
        _require(self.step == 0 and [e['index'] for e in releases] == list(self.windows),
                 'Incomplete collector evidence')
        for event in releases:
            event['early'] = self.windows[event['index']]
        self.trace.write_text(''.join(json.dumps(e, allow_nan=False)+'\n' for e in rows))


@contextmanager
def install():
    """Bind to the authenticated arena after the worker has set its import path."""
    gate = None

    def create(*args, **kwargs):
        nonlocal gate
        import arena
        _require(gate is None, 'Repeated worker')
        gate = EarlyGate(*args, **kwargs)
        play = arena.play

        def collect(*a, **kw):
            return gate.play(play, *a, **kw)

        stack.enter_context(patch.object(arena, 'play', collect))
        return gate

    with ExitStack() as stack, patch.object(duplex_worker, '_Gate', create):
        yield
        _require(gate is not None, 'Missing duplex worker')
        gate.finish()
