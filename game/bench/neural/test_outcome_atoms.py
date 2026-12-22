import unittest

import torch

from outcome_atoms import Forecast, SUPPORT, encode, differences


class Atoms(unittest.TestCase):
    def test_mass_and_mean_survive_interpolation(self):
        labels = torch.cat([SUPPORT, torch.linspace(-2, 2, 1001)])
        targets = encode(labels)
        self.assertTrue((targets >= 0).all())
        torch.testing.assert_close(targets.sum(1), torch.ones_like(labels))
        self.assertTrue(((targets > 0).sum(1) <= 2).all())
        torch.testing.assert_close(targets @ SUPPORT, labels)
        torch.testing.assert_close(targets[:len(SUPPORT)], torch.eye(len(SUPPORT)))
        with self.assertRaises(ValueError):
            encode(torch.tensor([2.0001]))

    def test_selection_uses_expected_value_and_respects_action_order(self):
        class Endpoints:
            def __call__(self, z, mean):
                scores = torch.full((*z.shape[:2], len(SUPPORT)), -100.)
                scores[..., 0] = 0.
                scores[..., -1] = z[..., 0]
                return scores

        z = torch.tensor([[[0.], [0.], [100.]]])
        p = torch.tensor([[.25, .25, .50]])
        moves = torch.tensor([[2, 0]])
        self.assertAlmostEqual(differences(Endpoints(), z, p, moves)[0], 1.)
        self.assertAlmostEqual(differences(Endpoints(), z, p, moves.flip(1))[0], -1.)
        initial = Forecast(1, torch.arange(len(SUPPORT)))
        self.assertEqual(differences(initial, z, p, moves)[0], 0.)


if __name__ == '__main__':
    unittest.main()
