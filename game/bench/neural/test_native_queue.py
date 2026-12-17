"""Scheduling must never substitute or reorder a deal's recorded choices."""
import json
from pathlib import Path
import tempfile
import unittest

import numpy as np

from native_queue import Deal, canonical, differences, dispatch, plan_queues


class NativeQueueTests(unittest.TestCase):
    def test_simultaneous_refills_and_final_long_game(self):
        self.assertEqual(dispatch([2, 2, 1, 5, 1], 2), [2, 2, 2, 2, 1, 1, 1])
        self.assertEqual(dispatch([3, 1, 4], 8), [3, 2, 2, 1])
        self.assertEqual(dispatch([1, 1, 1, 1], 1), [1, 1, 1, 1])
        with self.assertRaises(ValueError):
            dispatch([2, 0, 4], 2)

    def test_queues_preserve_registration_and_original_ordinal_through_round_boundaries(self):
        deals = [Deal(f'train/{i//3}/{i%3}', [i, i+1], [0], {}) for i in range(6)]
        with tempfile.TemporaryDirectory() as d:
            jobs = plan_queues(Path(d), deals, 2, 32)
            self.assertEqual([j.begin for j in jobs], [0, 2, 4])
            self.assertEqual(json.loads(jobs[1].seeds.read_bytes()), ['train/0/2', 'train/1/0'])
            for job in jobs:
                plan = json.loads(job.workload.read_bytes())
                self.assertEqual((plan['games'], plan['parallel']), (2, 2))
                self.assertEqual(plan['pairs'], [d.pair for d in deals[job.begin:job.begin+2]])
            with self.assertRaises(ValueError):
                plan_queues(Path(d), deals, 4, 2)

    def test_digest_ignores_batch_padding_and_dispatch_but_detects_prediction_changes(self):
        x = np.array([[1., 2., .4], [3., -np.inf, -.1], [-1., 0., .2]], dtype=np.float32)
        a = canonical([(np.arange(3), [2, 1, 2], x)], 3)
        batches = [(np.array([1]), [1], x[1:2, ::2]), (np.array([2, 0]), [2, 2], x[[2, 0]])]
        b = canonical(batches, 3)
        self.assertTrue(differences(a, b)['exact'])
        batches[1][2][0, 0] = 1.
        delta = differences(a, canonical(batches, 3))
        self.assertEqual(delta['changed'], 1)
        self.assertGreater(delta['mean_tv'], 0.)
        self.assertFalse(delta['exact'])
        x[1, 1] = 0.
        with self.assertRaisesRegex(ValueError, 'menu'):
            canonical([(np.arange(3), [2, 1, 2], x)], 3)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            canonical([batches[0], batches[0], batches[0]], 3)
