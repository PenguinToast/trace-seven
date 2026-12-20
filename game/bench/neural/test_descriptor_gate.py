"""Descriptor ownership, verification boundaries and restored assignment."""
from contextlib import contextmanager
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from compact_packet import HEADER
from descriptor_carry import Frames
from descriptor_gate import Crossover, enabled
import duplex_worker
import stock_gate
import stock_upload
import streaming_resident
from test_stock_gate import ARENA, INDEXED, archive, tagged


PLAN = Crossover(('test-a', 'test-b'))


def receipt(job, lane, i, *, repair=False):
    row = tagged(job, lane, i)
    row['upload'].update(indexed=True, primary=INDEXED)
    row['log'][0]['replayed'] = [0] if repair else []
    carry = enabled(PLAN.jobs.index(job), i)
    row['stage'] = dict(carry=carry, fallback=carry and repair,
                        frames=3 if carry else 0, rows=486 if carry else 0)
    return row


class Descriptors(unittest.TestCase):
    def test_frame_owns_storage_and_excludes_foreign_or_overlapping_rows(self):
        table = Frames()
        data = bytes(224)
        meta = np.zeros((2, 8), np.int32)
        meta[:, 2] = [4, 60]
        meta[:, 5] = 52
        first, second = table.retain(data, meta)
        first[2] = 23
        self.assertFalse(second.any() or any(data))
        for at, size in ((0, 52), (59, 52), (61, 52), (60, 51), (60, 53), (-1, 52), (2**31-1, 52)):
            meta[1, 2], meta[1, 5] = at, size
            with self.assertRaisesRegex(ValueError, 'packed ranges'):
                table.retain(data, meta)
        self.assertEqual(table.frames[0][1][1, 2], 60)
        spec = dict(version=2, dimensions=dict(state=48, board=32, actions=36))
        seqs = [SimpleNamespace(rows=[second, first])] + [SimpleNamespace(rows=[]) for _ in range(863)]
        with self.assertRaisesRegex(ValueError, 'Replaced or reordered'):
            table.stage(seqs, spec, 'cpu', None)

    def test_verified_archive_separates_indexed_inputs_from_retention(self):
        for device, job in enumerate(PLAN.jobs):
            clock, files, _ = archive(job)
            for lane in stock_gate.LANES:
                for i in range(40):
                    row = receipt(job, lane, i)
                    files[f'{lane}/{i:04d}.ready.json'] = json.dumps(row).encode()
            blocks = PLAN.blocks(job, files, clock)
            self.assertEqual([b['carry'] for b in blocks], [enabled(device, i) for i in range(8, 40, 4)])
            self.assertTrue(all((b['seconds'], b['interior_s']) == (80, 60) for b in blocks))
        for field, value in [('fallback', False), ('rows', 485), ('frames', 4), ('carry', 1)]:
            row = receipt('test-b', 'lane0', 8, repair=True)
            row['stage'][field] = value
            with self.assertRaisesRegex(ValueError, 'repair evidence'):
                PLAN.verify_marker(row, 'test-b', 'lane0', 8)
        self.assertIs(stock_gate.enabled, enabled)

    def test_repair_discards_all_descriptors_before_verified_stage(self):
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
                                receipt('test-b', 'lane0', int(p.name[:4])), receipt=Mock())
        sizes = iter((432, 82, 20, 0))

        def collect(*, simulator):
            if not simulator.shadow:
                self.assertIsNone(arena.descriptor_rows)
                return
            with simulator() as d:
                for n in (384, 82, 20):
                    d.receive(0)
                    meta = np.zeros((n, 8), np.int32)
                    meta[:, 2] = np.arange(n)*56+4
                    meta[:, 5] = 52
                    actor = SimpleNamespace(index=SimpleNamespace(buf=meta))
                    header = HEADER.pack(0, n*112, n, 0)
                    stock_upload.Primary.requests(actor, d, header, bytes(n*112), n)
                    self.assertEqual(len(arena.descriptor_rows([None]*n)), n)
                d.receive(0)
            arena.print(json.dumps(dict(arena=ARENA)))

        def indexed(simulator, play, args, kwargs):
            return play(*args, simulator=simulator, **kwargs), INDEXED

        arena = SimpleNamespace(play=collect, print=Mock(), descriptor_rows=None)
        stream = SimpleNamespace(prepare=lambda: streaming_resident.stage('final', {}, 'cpu', 'library'))
        path = lane/'0008.ready.json'
        expected = receipt('test-b', 'lane0', 8, repair=True)
        data = {k: v for k, v in expected.items() if k not in ('upload', 'stage')}
        with (patch.dict(sys.modules, arena=arena, stream_epoch=stream),
              patch.object(streaming_resident, 'stage', return_value='ordinary') as ordinary,
              patch.object(stock_upload.Primary, 'requests', return_value=[]),
              patch.object(stock_gate, 'primary', side_effect=indexed),
              PLAN.install(folder, 0, queue, streamed=True)):
            gate = duplex_worker._Gate(folder, 0, [8, 8], False, time.monotonic()+10, None)
            gate.event('rollout')
            arena.play(simulator=Simulator())
            arena.play(simulator=SimpleNamespace(shadow=False, reference=True, retry=[0]))
            with self.assertRaisesRegex(ValueError, 'Missing descriptor stage'):
                queue.receipt(path, data)
            ordinary.assert_not_called()
            self.assertEqual(stream.prepare(), 'ordinary')
            ordinary.assert_called_once_with('final', {}, 'cpu', 'library')
            queue.receipt(path, data)
            gate.event('saved')
        queue.receipt.assert_called_once_with(path, expected)


if __name__ == '__main__':
    unittest.main()
