"""Analytic checks on E916 directions and game aggregation."""
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from drift_capture import scores
import drift_report as drift


class DriftTests(unittest.TestCase):
    def test_slope_on_every_move_and_entropy_matches_finite_difference(self):
        p = torch.tensor([[.2, -.1, 1.4]], dtype=torch.double)
        q = torch.tensor([[-.6, .4, .4]], dtype=torch.double)
        rows = scores(p.repeat(3, 1), q.repeat(3, 1), torch.arange(3), torch.tensor([3]*3))
        d = q-p
        value = torch.tensor([.5, -1., .3], dtype=torch.double)
        def f(x):
            weights = (q+x*d).softmax(1)[0]
            return torch.stack([weights @ value, -(weights @ weights.log())])
        numerical = (f(.00001)-f(-.00001))/.00002
        probs = q.softmax(1)[0]
        self.assertAlmostEqual((probs @ rows[:, 0]).item(), 0., places=12)
        self.assertAlmostEqual(((probs*value) @ rows[:, 0]).item(), numerical[0].item(), places=9)
        self.assertAlmostEqual(-rows[0, 3].item(), numerical[1].item(), places=9)
        torch.testing.assert_close(scores(p.repeat(3, 1)+1, q.repeat(3, 1)-7, torch.arange(3),
                                          torch.tensor([3]*3)), rows)

    def test_exact_sharpening_leaves_no_rotated_signal(self):
        q = torch.tensor([[1., -2., -torch.inf], [-.3, .5, .2]], dtype=torch.double)
        detail = scores(q/2, q, torch.tensor([0, 2]), torch.tensor([2, 3]))
        labels = np.array([[4, 1, 0, 2, -1, .5], [4, 1, 7, 3, -1, -.1]])
        with patch.object(drift, 'GAMES', (4,)):
            data = drift.sums(np.column_stack((labels, detail)), 1)
        gain = drift.project(data, np.array([[1]]))
        self.assertAlmostEqual(gain['scale'][0], .5)
        self.assertAlmostEqual(gain['share'][0], 1.)
        for key in ('actor_residual', 'terminal_residual', 'score_residual'):
            self.assertAlmostEqual(gain[key][0], 0.)
        # Gaps in the sole-option histories cannot discount actor credit.
        expected = 500*((-.1+.8*(-1+.1)-.5)*detail[0, 0] + (-1+.1)*detail[1, 0])
        self.assertAlmostEqual(gain['actor'][0], float(expected))

    def test_reject_selected_padding_and_conflicting_results(self):
        logits = torch.tensor([[.1, .2, -torch.inf]])
        with self.assertRaises(ValueError):
            scores(logits, logits, torch.tensor([2]), torch.tensor([2]))
        bad = np.array([[4, 0, 0, 2, -1, 0, 1, 2, 3, 4, 5], [4, 1, 0, 2, -1, 0, 1, 2, 3, 4, 5]])
        with patch.object(drift, 'GAMES', (4,)), self.assertRaises(ValueError):
            drift.sums(bad, 0)


if __name__ == '__main__':
    unittest.main()
