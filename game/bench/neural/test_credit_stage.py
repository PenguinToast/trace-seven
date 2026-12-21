"""E964. Fail closed on invalid, replaced or rejected provisional histories."""
import os
from pathlib import Path
import sys
from threading import Event
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
if __name__ == '__main__' and sys.platform == 'win32':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', OPENBLAS_NUM_THREADS='1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')
    from circuit_panels import place_scorer
    place_scorer(0xf0000)

import numpy as np

from credit_stage import Builder, Flight, Frames, stream


SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36))


def sample():
    # One input per seat, stored out of order within each frame.
    storage = Frames()
    seats = []
    for offset in range(0, 864, 288):
        data = np.zeros((288, 125), dtype='<i2')
        data[:, 4:6] = 1
        data[:, 7] = np.tile([-1, 1], 144)
        entries = np.zeros((288, 8), np.int32)
        entries[:, 0] = (offset + np.arange(288))//2
        entries[:, 1] = 1-np.arange(288)%2
        entries[:, 2] = 4+125*np.arange(288)
        entries[:, 3:6] = [1, 1, 121]
        rows = storage.retain(data.tobytes(), entries)
        seats.extend(rows[i ^ 1] for i in range(288))
    return (storage, [dict(i=i, winner='corp') for i in range(432)],
            [[(r,)] for r in seats], [SimpleNamespace(rows=[r]) for r in seats])


def stub():
    b = Builder.__new__(Builder)
    b.free = Mock()
    b.read = Mock(return_value=1)
    b.build = Mock(return_value=31)
    return b


class CreditStage(unittest.TestCase):
    def test_background_lifetime_and_admission(self):
        storage, results, histories, seqs = sample()
        b, entered, resume = stub(), Event(), Event()

        def hold(*args):
            entered.set()
            if not resume.wait(5):
                raise ValueError('Packing never released')
            return 31
        b.build.side_effect = hold
        with (Flight(b) as job, patch.object(stream, '_Cache', return_value=SimpleNamespace()) as attach,
              patch.object(stream, '_Layout', return_value='ok')):
            job.submit(storage, results, histories)
            try:
                self.assertTrue(entered.wait(5))
                self.assertFalse(job.future.done())
                with self.assertRaises(ValueError):
                    histories[0][0][0][3] = -1
                with self.assertRaisesRegex(ValueError, 'single|whole'):
                    job.submit(storage, results, histories)
                attach.assert_not_called()
                b.free.assert_not_called()
            finally:
                resume.set()
            self.assertEqual(job.admit(seqs, SPEC, verified=True), 'ok')
            with self.assertRaisesRegex(ValueError, 'verified'):
                job.admit(seqs, SPEC, verified=True)
        b.free.assert_called_once_with(31)
        self.assertIsNone(job.frames)

    def test_no_credit_attachment_after_replacement_or_failure(self):
        for event in ('unverified', 'repair', 'reordered', 'replaced', 'exception'):
            storage, results, histories, seqs = sample()
            b = stub()
            with self.subTest(event=event), self.assertRaises(ValueError), patch.object(stream, '_Cache') as attach:
                with Flight(b) as job:
                    job.submit(storage, results, histories)
                    if event == 'repair':
                        job.discard()
                    if event == 'reordered':
                        seqs.reverse()
                    if event == 'replaced':
                        seqs[0].rows[0] = seqs[0].rows[0].copy()
                    if event == 'exception':
                        raise ValueError('Audit rejected')
                    job.admit(seqs, SPEC, verified=(event != 'unverified'))
            attach.assert_not_called()
            b.free.assert_called_once_with(31)

    def test_missing_winner_never_starts(self):
        storage, results, histories, _ = sample()
        b = stub()
        results[20]['winner'] = None
        with Flight(b) as job, self.assertRaisesRegex(ValueError, 'Unsettled'):
            job.submit(storage, results, histories)
        b.build.assert_not_called()
        b.free.assert_not_called()

    def test_error_after_native_allocation_frees_one_owner(self):
        storage, results, histories, seqs = sample()
        b = stub()
        b.read.return_value = 0
        with self.assertRaisesRegex(ValueError, 'maxima'), Flight(b) as job:
            job.submit(storage, results, histories)
            job.admit(seqs, SPEC, verified=True)
        b.free.assert_called_once_with(31)


if __name__ == '__main__':
    unittest.main()
