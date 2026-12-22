"""Separating an allocation change and a forecast change requires a cross term."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from fork_sparse_layout import attribution


class LayoutEffect(unittest.TestCase):
    def test_forecast_noise_can_cancel_part_of_the_mask_change(self):
        single,full,fixed,actual = torch.tensor([[3.,2.],[5.,2.],[4.,3.],[4.,2.]])
        result = attribution(single,full,fixed,actual)
        self.assertAlmostEqual(result['fixed']['projection'],.5)
        self.assertEqual(result['batch_over_reference'],.5)
        self.assertEqual(result['squared'],[.5,.25,-.5])
        self.assertAlmostEqual(sum(result['squared']),.25)
        with self.assertRaisesRegex(ValueError,'No reference update'):
            attribution(single,single,fixed,actual)
