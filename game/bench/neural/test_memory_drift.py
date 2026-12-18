"""Causal swap controls for comparing recurrent seat histories."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from memory_drift import compare, trajectory
from model import batch_rows
from test_belief_loss import learner
from test_restore import position


class MemorySwapTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        cls.net, _ = learner()
        cls.net.eval().requires_grad_(False)

    @torch.inference_mode()
    def test_capture_is_strictly_before_this_choice(self):
        rows = [position(True), position(True, previous=1, forced=True),
                position(False, previous=2)]
        before = torch.randn(1, self.net.width)
        _, _, final, previous = trajectory(self.net, rows, before)
        # Independent serial evaluation must see exactly the same priors.
        serial = before
        for i, row in enumerate(rows):
            torch.testing.assert_close(previous[i:i+1], serial)
            _, _, _, serial = self.net(*batch_rows([row], 'cpu', self.net.spec), hidden=serial)
        torch.testing.assert_close(final, serial)
        self.assertFalse(self.net.history._forward_hooks)

    def test_skipped_chunk_preserves_last_real_observation(self):
        pairs = [(position(True), position(False))]
        for i in range(1, 5):
            pairs.append((position(True, previous=i, forced=i < 4),
                          position(False, previous=1, forced=i < 4)))
        single = compare(self.net, pairs, True, size=1)
        all_rows = compare(self.net, pairs, True)
        self.assertEqual(set(single), {0, 2})
        self.assertEqual(single[2]['decisions'], 1)
        self.assertAlmostEqual(single[0]['memory_mse'], 0.)
        self.assertGreater(single[2]['memory_mse'], 0.)
        for group in single:
            for key, metric in single[group].items():
                self.assertAlmostEqual(metric, all_rows[group][key], places=5)

    def test_first_difference_is_only_in_the_current_row(self):
        shared = position(True, side=0)
        different = [(shared, shared), (position(True, 0, 1), position(False, 0, 1))]
        result = compare(self.net, different, False)[0]
        self.assertEqual(result['decisions'], 2)
        self.assertAlmostEqual(result['memory_mse'], 0.)
        self.assertGreater(result['row_mse'], 0.)
        self.assertAlmostEqual(result['row_mse'], result['both_mse'])
        self.assertAlmostEqual(result['row_kl'], result['both_kl'], places=6)
        self.assertEqual(result['control_full'] + result['control_small'], 0)
        with self.assertRaises(ValueError):
            compare(self.net, [(shared, shared), (position(True, 1, 1), position(False, 1, 1))], False)


if __name__ == '__main__':
    unittest.main()
