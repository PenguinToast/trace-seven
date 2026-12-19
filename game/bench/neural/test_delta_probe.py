"""Forecast targets and paired comparisons for the frozen E547 readout."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import delta_probe as probe


class DeltaProbe(unittest.TestCase):
    def test_chronology_and_terminal_padding_are_game_and_seat_local(self):
        data = dict(game=np.array([2, 4, 2, 2, 4, 2, 4, 2, 4]),
                    seat=np.array([0, 1, 1, 0, 0, 1, 1, 0, 1]),
                    v=np.array([.1, .3, -.4, .6, -.1, .7, -.5, .8, -.9]),
                    z=np.array([1, 1, -1, 1, -1, -1, 1, 1, 1]), count=np.full(9, 3))
        data.update({k: np.arange(9)[:, None] for k in ('context', 'mean', 'chosen', 'shuffled')})
        corp = probe.seat_rows(data, 0)
        runner = probe.seat_rows(data, 1)
        np.testing.assert_allclose(corp['delta'], [.7, .4, .2, -.9])
        np.testing.assert_allclose(runner['delta'], [-.6, -1.7, -1.2, 1.5, 1.9])
        np.testing.assert_array_equal(corp['live'], [True, False, False, False])
        np.testing.assert_array_equal(runner['live'], [False, False, True, False, False])
        np.testing.assert_array_equal(corp['chosen'][:, 0], [0, 3, 7, 4])
        data['count'][3] = 1
        with self.assertRaises(ValueError):
            probe.seat_rows(data, 0)

    def test_shuffled_choices_stay_legal_and_can_match_the_recorded_one(self):
        n = 100
        logits = np.tile([0., np.log(3.), -np.inf], (n, 1))
        readout = np.tile(np.array([[1.], [5.], [1000.]]), (n, 1, 1))
        mean, chosen, shuffled, prob = probe.features(
            logits, np.full(n, 2), readout, np.ones(n, dtype=int), np.random.default_rng(2))
        np.testing.assert_allclose(mean, 4.)
        np.testing.assert_allclose(chosen, 1.)
        np.testing.assert_allclose(prob, .75)
        np.testing.assert_allclose(np.unique(shuffled), [-3., 1.])
        with self.assertRaises(ValueError):
            probe.features(logits, np.full(n, 2), readout, np.full(n, 2), np.random.default_rng(2))

    def test_held_out_signal_and_paired_game_intervals(self):
        def rows(offset):
            y = np.array([1., -1.] * 4)
            return dict(game=np.repeat(np.arange(4)+offset, 2), z=y, v=np.zeros(8), delta=y.copy(),
                        live=np.ones(8, dtype=bool), context=np.ones((8, 1)), mean=np.zeros((8, 1)),
                        chosen=y[:, None], shuffled=np.array([1., 1., -1., -1.]*2)[:, None])
        train, test = rows(0), rows(10)
        with self.assertRaisesRegex(ValueError, 'Repeated registration'):
            probe.losses(train, train)
        losses = probe.losses(train, test)
        self.assertTrue((losses['chosen_minus_shuffled_mse'] < 0).all())
        self.assertTrue((losses['chosen_minus_state_brier'] < 0).all())
        # Changing future values in test changes the loss, never the fitted head.
        altered = probe.losses(train, dict(test, delta=-test['delta']))
        np.testing.assert_array_equal(altered['chosen_brier'], losses['chosen_brier'])
        ids = np.array([0, 1, 1, 1, 1])
        metrics = dict(score=(ids == 1).astype(float), paired=np.zeros(5))
        out = probe.summarize([(dict(game=ids, live=ids >= 0), metrics)], primary=True)
        self.assertEqual((out['choices'], out['games']), (5, 2))
        self.assertEqual(out['score']['mean'], .8)
        self.assertEqual(out['score']['game_mean'], .5)
        self.assertEqual(out['score']['paired95'], [0., 1.])
        self.assertEqual(out['paired']['paired95'], [0., 0.])


if __name__ == '__main__':
    unittest.main()
