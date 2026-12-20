"""Clock, isolated recovery, and restart guarantees for E831."""
from contextlib import contextmanager
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import duplex_worker
import early_duplex
import stock_gate
from test_handoff_crossover import archive, marker


PLAN = stock_gate.Crossover(('test-a', 'test-b'))
ARENA = dict(games=432, neural_steps=486, batches=3, upload_bytes=300000)
INDEXED = dict(frames=3, rows=486, cold=0, dynamic=20, indexed=466, indexed_bytes=200000, upload_bytes=300000)


def tagged(job, lane, i):
    r = marker(job, lane, i)
    del r['handoff']
    active = stock_gate.enabled(PLAN.jobs.index(job), i)
    r['upload'] = dict(job=job, lane=lane, iteration=i, indexed=active, arena=ARENA,
                       primary=INDEXED if active else None)
    return r


class UploadTests(unittest.TestCase):
    def test_clock_retains_both_lanes_and_uses_provisional_tape(self):
        for device, job in enumerate(PLAN.jobs):
            clock, files, _ = archive(job)
            for lane in stock_gate.LANES:
                for i in range(40):
                    files[f'{lane}/{i:04d}.ready.json'] = json.dumps(tagged(job, lane, i)).encode()
            head = 'lane0/0008'
            files[head+'.provisional.json'] = files[head+'.choices.json']
            files[head+'.choices.json'] = json.dumps([[0]]*432).encode()
            blocks = PLAN.blocks(job, files, clock)
            order = [False, True, True, False, True, False, False, True]
            self.assertEqual([b['indexed'] for b in blocks], order[::-1] if device else order)
            self.assertTrue(all((b['seconds'], b['interior_s']) == (80, 60) for b in blocks))
            files[head+'.provisional.json'] = files[head+'.choices.json']
            with self.assertRaisesRegex(ValueError, 'primary tape'):
                PLAN.verify_archive(job, files)

    def test_uploads_reconciled_before_resume(self):
        for k in INDEXED:
            r = tagged('test-b', 'lane1', 8)
            r['upload']['primary'] = dict(INDEXED, **{k: INDEXED[k]+1 if k != 'indexed_bytes' else 400000})
            with self.subTest(k=k), self.assertRaisesRegex(ValueError, 'upload evidence'):
                PLAN.verify_marker(r, 'test-b', 'lane1', 8)
        r = tagged('test-a', 'lane0', 8)
        r['upload']['indexed'] = 0
        with self.assertRaisesRegex(ValueError, 'assignment'):
            PLAN.verify_marker(r, 'test-a', 'lane0', 8)

    def test_restored_worker_releases_at_32_and_excludes_repairs(self):
        class Simulator:
            shadow, retry = True, None
            remaining = [432]

            @contextmanager
            def __call__(self):
                yield self

            def receive(self, _):
                self.remaining[0] = next(sizes)

        folder = Path(self.enterContext(TemporaryDirectory()))
        lane = folder/'test-b'/'lane0'
        info = dict(commands=[['workload', str(lane)]], smoke=False, serial=False, rounds=40, starts=[8, 8])
        queue = SimpleNamespace(read=lambda p: info if p.name == 'run.json' else
                                tagged('test-b', 'lane0', int(p.name[:4])), receipt=Mock())
        sizes = iter((432, 82, 20, 0))
        def collect(*, simulator):
            if simulator.shadow:
                with simulator() as d:
                    for released in (False, False, True, True):
                        d.receive(0)
                        self.assertEqual((folder/'collected-16').exists(), released)
                arena.print(json.dumps(dict(arena=ARENA)))
            else:
                arena.print(json.dumps(dict(arena=dict(games=1))))

        def indexed(simulator, play, args, kwargs):
            return play(*args, simulator=simulator, **kwargs), INDEXED

        cuda = Mock()
        cuda.memory_reserved.return_value = 22
        cuda.get_device_properties.return_value.total_memory = 100
        cls = early_duplex.EarlyGate
        arena = SimpleNamespace(play=collect, print=Mock())
        path = lane/'0008.ready.json'
        expected = tagged('test-b', 'lane0', 8)
        data = {k: v for k, v in expected.items() if k != 'upload'}
        prepare = Mock(side_effect=lambda: gate.step)
        stream = SimpleNamespace(prepare=prepare)
        with (patch.dict(sys.modules, arena=arena, stream_epoch=stream, streaming_resident=Mock()),
              patch.object(stock_gate, 'primary', side_effect=indexed) as call,
              PLAN.install(folder, 0, queue, streamed=True)):
            gate = duplex_worker._Gate(folder, 0, [8, 8], False, time.monotonic()+10, cuda)
            gate.event('rollout')
            with self.assertRaisesRegex(ValueError, 'Missing primary'):
                stream.prepare()
            prepare.assert_not_called()
            arena.play(simulator=Simulator())
            arena.play(simulator=SimpleNamespace(shadow=False, reference=True, retry=[9]))
            call.assert_called_once()
            with self.assertRaisesRegex(ValueError, 'Unverified'):
                queue.receipt(path, data)
            self.assertEqual(stream.prepare(), 3)
            with self.assertRaisesRegex(ValueError, 'repeated verification'):
                stream.prepare()
            prepare.assert_called_once()
            queue.receipt(path, data)
            gate.event('saved')
        self.assertIs(stream.prepare, prepare)
        self.assertIs(early_duplex.EarlyGate, cls)
        queue.receipt.assert_called_once_with(path, expected)
