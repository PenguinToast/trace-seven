"""Verify donor exclusion, policy averaging and identity of independent replays."""
from collections import Counter
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sibling_pool as pool


class TestPooling(unittest.TestCase):
    def test_no_training_lane_scores_itself_and_exposure_is_balanced(self):
        for index, width in enumerate((1, 2, 4)):
            counts = Counter()
            for key in pool.KEYS:
                group = pool.donors(*key)[index]
                self.assertEqual(len(set(group)), width)
                self.assertNotIn(key, group)
                self.assertTrue(all(i != key[1] for _, i in group))
                counts.update(group)
            self.assertEqual(counts, Counter({k: width for k in pool.KEYS}))

    def test_average_rounds_once_and_never_mixes_private_heads(self):
        parent = {k+'.weight': torch.tensor([7.]) for k in ('history', 'value', 'effects', 'belief')}
        actors = [{k: torch.tensor([n]) for k in parent} for n in (1e8, 1., -1e8, 3.)]
        mean = pool.average(parent, actors)
        self.assertEqual(mean['history.weight'].item(), 1.)
        self.assertTrue(all(mean[k].item() == 7 for k in parent if k != 'history.weight'))
        self.assertEqual(parent['history.weight'].item(), 7.)
        actors[3]['history.weight'][0] = torch.nan
        with self.assertRaises(ValueError):
            pool.average(parent, actors)

    def test_disallow_different_menu_or_forecast(self):
        original = np.ones((4, 14))
        for i in (2, 5, 6):
            shifted = original.copy()
            shifted[2, i] += 1e-4
            with self.assertRaises(ValueError):
                pool.compare(original, shifted)
        new = original.copy()
        new[:, 7:] += .1
        self.assertEqual(pool.compare(original, new), 0.)


if __name__ == '__main__':
    unittest.main()
