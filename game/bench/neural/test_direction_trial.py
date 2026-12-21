"""Causal and marginal controls for E1127."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import direction_trial as trial
import direction_results as score


class Coherence(unittest.TestCase):
    def test_every_sign_pair_returns_ordinary_marginal_and_ignores_padding(self):
        logits = torch.tensor([[4., 1., -torch.inf], [-2., 1., -3.], [0., -torch.inf, -torch.inf]])
        p = logits.softmax(1)
        h = torch.randn(3, 3, 192, generator=torch.Generator().manual_seed(91))
        h[~logits.isfinite()] = 1e3
        for direction in trial.directions().T:
            signs = direction.expand(3, -1)
            plus, minus = [trial.tilt(logits.log_softmax(1), h, s).softmax(1) for s in (signs, -signs)]
            torch.testing.assert_close((plus+minus)/2, p, atol=2e-7, rtol=2e-6)
            self.assertTrue(torch.equal(plus > 0, p > 0))
            self.assertTrue((plus <= p*(1+trial.ETA+1e-6)).all())
            self.assertFalse(torch.equal(plus, minus))
        same = torch.ones_like(h)
        torch.testing.assert_close(trial.tilt(logits, same, signs), logits)
        with self.assertRaises(ValueError):
            trial.tilt(logits, h, signs, strength=1)

    def test_persistence_is_scoped_to_deal_and_does_not_consume_sampling_rng(self):
        persistent = trial.Measure('a', 'persistent', 3)
        redraw = trial.Measure('a', 'redraw', 3)
        expected = trial.codes('a', 1)
        first = expected.randrange(16)
        self.assertEqual(persistent.code(1), first)
        self.assertEqual(redraw.code(1), first)
        redraw.calls[1] = 1
        for _ in range(24):
            # Noise on another table cannot perturb table one's stream.
            redraw.calls[0] += 1
            redraw.code(0)
            self.assertEqual(redraw.code(1), expected.randrange(16))
            self.assertEqual(persistent.code(1), first)

    def test_only_different_turns_contribute_to_alignment(self):
        x = (3, 1, {1: .5, 2: -.5}, .5)
        y = (5, 2, {1: -.25, 2: .25}, .375)
        self.assertEqual(trial.sequence([x, x])['align'], 0)
        self.assertEqual(trial.sequence([x, x, y])['align'], -.5)
        self.assertEqual(trial.sequence([])['align'], 0)
        with self.assertRaises(ValueError):
            trial.sequence([y, x])

    def test_repeated_pairs_are_clustered_and_no_winner_can_override_the_screen(self):
        left = np.ones((4, len(score.METRICS)))
        draws = np.array([[0, 0, 2, 2], [1, 1, 3, 3]])
        delta = score.paired(np.stack([left, -left]), draws)
        self.assertEqual(delta['align']['paired95'], [0, 0])
        arms = {arm: dict(kinds=5, titles=4, kl_per_choice=.01, win=1.) for arm in trial.ARMS}
        effects = {'clean': delta, 'redraw': delta}
        self.assertFalse(score.screen(arms, effects)['replicate'])
        delta['align'] = dict(by_job=[1, 1], paired95=[.1, 2])
        self.assertTrue(score.screen(arms, effects)['replicate'])
        arms['persistent']['titles'] = 3
        self.assertFalse(score.screen(arms, effects)['replicate'])


if __name__ == '__main__':
    unittest.main()
