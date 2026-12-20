"""A staged learner has to preserve the dense diagnostics and both epoch receipts."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ordered_learner import inspect_links
import shared_epoch
import stream_epoch as stream
from test_shared_epoch import marker


def observation(left, right):
    row = np.zeros(52 + 32 * len(left) + 8, dtype=np.int16)
    row[0] = len(left)
    slots = row[52:-8].reshape(-1, 32)
    slots[:, 20] = left
    slots[:, 21] = right
    return row


class StreamTest(unittest.TestCase):
    def test_only_the_selected_library_can_verify_both_passes(self):
        standard = shared_epoch.LIBRARIES
        for log in (marker(), marker(False)):
            with self.assertRaises(ValueError):
                stream.verify(log)
            self.assertIs(shared_epoch.LIBRARIES, standard)
        log = marker()
        receipt = log[-1]['shared']
        receipt['library'] = stream.LIBRARIES['cuda']
        self.assertIs(stream.verify(log), log[-1]['ordered_ppo'])
        with self.assertRaises(ValueError):
            shared_epoch.verify(log)
        receipt['passes'][1]['steps'] -= 1
        with self.assertRaises(ValueError):
            stream.verify(log)
        self.assertIs(shared_epoch.LIBRARIES, standard)

    def test_both_cloud_lanes_must_verify_from_the_first_saved_update(self):
        from ordered_curve_results import coverage

        def receipt(i, *, device='cuda', ordinary=False, dense=False, incomplete=False):
            log = marker(not dense)
            log[0]['iteration'] = i
            timer = log[-1]
            timer.update(epochs_s=[.3, .2], rollout_s=.3, credit_s=.1, staging_s=.04, save_s=.06)
            if not (dense or ordinary):
                timer['shared'].update(device=device, library=stream.LIBRARIES[device])
            if incomplete:
                timer['shared']['passes'][1]['steps'] -= 1
            return json.dumps(dict(log=log))

        runs = {lane: dict(decisions=1220) for lane in ('lane0', 'lane1')}
        files = {f'{lane}/{i:04d}.ready.json': receipt(i) for lane in runs for i in range(2)}
        checked = coverage(files, runs, rounds=2, streamed=True)
        for lane in runs:
            self.assertEqual(checked[lane]['fallback']['shared'], 2)
            self.assertEqual(checked[lane]['observations'], 2060)
            self.assertEqual(checked[lane]['backward'], 8)
        with self.assertRaises(ValueError):
            coverage(files, runs, rounds=2, shared=True)
        for bad in [dict(device='cpu'), dict(ordinary=True), dict(dense=True), dict(incomplete=True)]:
            altered = files | {'lane1/0000.ready.json': receipt(0, **bad)}
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                coverage(altered, runs, rounds=2, streamed=True)

    def test_failure_in_final_accounting_restores_reference(self):
        standard = shared_epoch.LIBRARIES
        learner = object.__new__(stream.Streamed)
        def check(instance):
            self.assertIs(instance, learner)
            self.assertIs(shared_epoch.LIBRARIES, stream.LIBRARIES)
            raise ValueError('missing tail')
        with patch.object(shared_epoch._Shared, 'finish', check):
            with self.assertRaisesRegex(ValueError, 'missing tail'):
                learner.finish()
        self.assertIs(shared_epoch.LIBRARIES, standard)

    def test_count_null_self_deliveries_across_chunks_and_seats(self):
        first = [observation([2, 0], [0, 1])] * 1023
        second = [observation([0, 1, 1], [2, 3, 1]), observation([2, 1, 4, 0], [4, 4, 4, 0])]
        rows = first + second
        info = np.zeros((len(rows), 6), dtype=np.int64)
        info[:, 1] = [row[0] for row in rows]
        info[:, 0] = 1 + info[:, 1].cumsum() - info[:, 1]
        dense = np.vstack([np.zeros((1, 32), dtype=np.int16)] +
                          [row[52:-8].reshape(-1, 32) for row in rows])
        data = [SimpleNamespace(rows=first), SimpleNamespace(rows=second)]
        self.assertEqual(stream.peaks(data), [3, 4])
        self.assertEqual(stream.peaks(data), inspect_links(dense, info))
        for bad in (-1, 5):
            second[1][52+21] = bad
            with self.assertRaisesRegex(ValueError, 'outside observation'):
                stream.peaks(data)


if __name__ == '__main__':
    unittest.main()
