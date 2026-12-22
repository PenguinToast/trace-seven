"""Verify decision clocks, absorbing outcomes and multi-turn backups."""
import unittest

import numpy as np

import successor_credit as s


class TransitionTests(unittest.TestCase):
    def test_second_round_forecast_uses_increment_in_probability_units(self):
        from successor_gap import contrasts
        predicted = np.zeros((1, len(s.NAMES)))
        predicted[0, s.NAMES.index('model1')] = .2
        predicted[0, s.NAMES.index('model2')] = -.1
        results = {k: (y, x) for k, y, x in contrasts(predicted, np.array([[.25, .1, 1.]]))}
        np.testing.assert_allclose(results['second_round'], [[-.15], [-.15]])
        np.testing.assert_allclose(results['extend_to_two'], [[0.], [-.15]])
        np.testing.assert_allclose(results['extend_to_terminal'], [[.9], [-.15]])

    def test_terminal_and_skipped_round_never_borrow_the_next_game(self):
        game = np.array([2, 2, 2, 2, 5, 5])
        turn = np.array([2, 2, 3, 6, 1, 1])
        r = np.array([.3, .6, .8, .1, -1., -.2])
        d, jump, ordinal, direct, span = s.edges(game, turn, r)
        np.testing.assert_allclose(d, [-.3, -.2, .7, .1, -.8, -.2])
        np.testing.assert_array_equal(jump, [0, 1, 3, -1, 0, -1])
        np.testing.assert_array_equal(ordinal, [0, 1, 0, 0, 0, 1])
        np.testing.assert_allclose(direct[:, 0], [-.5, -.2, .7, .1, -1., -.2])
        np.testing.assert_allclose(direct[:, 1], [.2, .5, .7, .1, -1., -.2])
        np.testing.assert_array_equal(span[:, 1], [3, 2, 1, 1, 2, 1])
        with self.assertRaises(ValueError):
            s.edges(game, turn[::-1], r)

    def test_probabilities_include_absorption_and_rollover(self):
        # A has a 1/2 chance of continuing this turn at B, 1/4 of
        # reaching C next turn and 1/4 of ending. B always reaches C.
        # C stays at D this turn. D ends. The last feature is an
        # action deviation, whose future expectation must be zero.
        same, advance = np.zeros((5, 4)), np.zeros((5, 4))
        same[0, 1], advance[0, 2], advance[1, 2], same[2, 3] = .5, .25, 1., 1.
        same[4, 1], advance[4, 2] = -.2, .2
        d = np.array([.1, .2, .3, .4, -.1])
        expected = np.array([[.2, .725], [.2, .9], [.7, .7], [.4, .4], [-.14, -.14]])
        np.testing.assert_allclose(s.compose(d, same, advance), expected)
        np.testing.assert_allclose(s.compose(d, same, advance, depth=1), np.repeat(d[:, None], 2, 1))

    def test_shuffle_preserves_clock_and_interruption(self):
        turn = np.repeat([2, 3], 60)
        ordinal = np.tile(np.arange(3), 40)
        jump = np.tile([-1, 0, 1, 2], 30)
        p = s.shuffle_indices(turn, ordinal, jump, np.random.default_rng(3))
        np.testing.assert_array_equal(np.sort(p), np.arange(len(turn)))
        for a in (turn, ordinal, jump):
            np.testing.assert_array_equal(a[p], a)
        frozen = (jump < 0) | (jump > 1)
        np.testing.assert_array_equal(p[frozen], np.flatnonzero(frozen))
        self.assertGreater(np.sum(p != np.arange(len(p))), 10)

    def test_future_held_evidence_cannot_change_a_fitted_direction(self):
        rng = np.random.default_rng(4)
        game = np.repeat(np.arange(24), 6)
        n = len(game)
        z = rng.normal(size=(2*n, s.WIDTH))
        data = dict(game=game, match=game, n=np.full(n, 2), p=np.full(2*n, .5), z=z,
                    turn=np.tile([1, 1, 2, 2, 3, 3], 24), logged=rng.integers(2, size=n),
                    terminal=rng.normal(size=n), state=rng.normal(size=(n, 24)))
        before, _ = s.fit(data, 0, 0)
        held = game%3 == 0
        for name in ('terminal', 'state'):
            data[name][held] = np.nan
        z[np.repeat(held, 2)] = np.nan
        after, _ = s.fit(data, 0, 0)
        for name in s.NAMES:
            np.testing.assert_array_equal(before[name], after[name])
            projected = z.reshape(n, 2, -1)[~held]@before[name]
            self.assertAlmostEqual(np.mean(projected.var(1)), .01, places=10)


if __name__ == '__main__':
    unittest.main()
