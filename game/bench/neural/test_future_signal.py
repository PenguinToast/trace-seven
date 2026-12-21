"""Check E906 game separation, matched probe updates and paired resampling."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import future_signal as probe


class Signal(unittest.TestCase):
    def test_two_complete_passes_without_a_held_out_game_or_future_gradient(self):
        torch.set_num_threads(1)
        seat = np.arange(2*probe.ORDINARY).repeat(17)
        game, side = seat//2, seat%2
        order = list(probe.batches(game, side))
        train = np.flatnonzero(game % 5 != 4)
        self.assertTrue(all(0 < len(row) <= 1024 for row in order))
        for rows in np.array_split(torch.cat(order).numpy(), 2):
            np.testing.assert_array_equal(np.sort(rows), train)
        self.assertEqual(len(set(game)-set(game[train])), 86)

        rng = torch.Generator().manual_seed(17)
        x = torch.randn(len(game), 6, generator=rng, requires_grad=True)
        target = torch.randn(len(game), probe.KINDS, generator=rng)
        heads = probe.fit(game, side, x, x, target)
        target[game % 5 == 4] = float('nan')
        again = probe.fit(game, side, x, x, target)
        self.assertIsNone(x.grad)
        self.assertIsNot(heads[0].opt, heads[1].opt)
        for head in (*heads, *again):
            self.assertEqual(head.steps, len(order))
            torch.testing.assert_close(head.state_dict(), heads[0].state_dict(), atol=0, rtol=0)

    def test_substitution_and_separate_fit_use_their_respective_parameters(self):
        a, b = [probe.Forecast(2, 'probe', 'cpu') for _ in range(2)]
        with torch.no_grad():
            a.weight[0, 0] = 2
            b.weight[0, 0] = 3
        err = probe.errors((a, b), torch.ones(1, 2), torch.full((1, 2), 2.), torch.zeros(1, probe.KINDS))
        np.testing.assert_array_equal(err, [[4, 0, 16, 36]])

    def test_long_games_remain_one_paired_cluster_with_row_weighted_loss(self):
        game = np.r_[np.repeat(probe.HELD[0], 100), probe.HELD[1:]]
        losses = np.ones((len(game), 4))
        losses[:100, 1] = 3
        # The two draws each contain only copies of a single game.
        draws = np.repeat([[0], [1]], len(probe.HELD), 1)
        result = probe.summarize(game, losses, draws)
        self.assertAlmostEqual(result['reduction']['zero']['menu'], 200/len(game))
        np.testing.assert_allclose(result['reduction']['zero']['ci95'], [0.05, 1.95])
        self.assertEqual(result['reduction']['fitted_mean']['ci95'], [0, 0])
        with self.assertRaisesRegex(ValueError, 'Training game'):
            probe.summarize(game-1, losses, draws)


if __name__ == '__main__':
    unittest.main()
