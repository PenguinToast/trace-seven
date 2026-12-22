"""Each sampled action keeps its own ratio and both lines share a denominator."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_follow_loss as f
from test_fork_followthrough import row


class Weighting(unittest.TestCase):
    def test_different_lengths_keep_each_action_and_clip_before_mixing(self):
        # A large positive ratio and a small negative one are both clipped.
        ratios = torch.tensor([2.,.5,.5,2.],requires_grad=True)
        values = f.surrogate(ratios.log(),torch.zeros(4),torch.tensor([1.,-1.,1.,-1.]))
        result = f.blend(.25,values[:1].sum(),values[1:].sum())
        self.assertAlmostEqual(float(result.detach()),.25*1.2+.75*(-.8+.5-2),places=5)
        result.backward()
        torch.testing.assert_close(ratios.grad,torch.tensor([0.,0.,.75,-.75]))
        self.assertEqual(float(f.blend(.25,values[:0].sum(),values[-1]).detach()),-1.5)
        with self.assertRaisesRegex(ValueError,'weight'):
            f.blend(1.1,values[0],values[1])

    def test_recurrent_blocks_keep_primary_boundaries_and_no_unearned_rows(self):
        rows = [row(1,1) for _ in range(50)]
        for i in (14,15,17,49):
            rows[i] = row(1)
        line = f.study.Line(rows,[(-.1,0.,np.zeros(2))]*len(rows),14,.5)
        self.assertEqual(f.blocks(line),[(0,[(15,.5)]),(16,[(1,.5)]),(48,[(1,.5)])])
        self.assertEqual(f.blocks(f.study.Line(rows,line.behavior,49,.5)),[])

    def test_conditional_second_moment_with_opposing_directions(self):
        x = torch.tensor([2.,0.])
        y = torch.tensor([-1.,2.])
        a,b,removed = f.moments(.25,x,y)
        self.assertAlmostEqual(a,4.75)
        self.assertAlmostEqual(b,2.3125)
        self.assertAlmostEqual(removed,2.4375)
        self.assertEqual(f.moments(.25,x,x),[4.,4.,0.])
        self.assertEqual(f.moments(.75,y,x),[a,b,removed])
