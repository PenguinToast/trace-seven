import unittest

import numpy as np

from turn_critic_score import compare, first_menu, paired


class TestTurnCriticScore(unittest.TestCase):
    def test_turn_boundaries_and_non_main_rows(self):
        turn = np.array([0, 2, 2, 3, 5, 5])
        main = np.array([0, 1, 1, 0, 0, 1])
        np.testing.assert_array_equal(first_menu(turn, main), [0, 1, 0, 0, 0, 1])
        self.assertFalse(first_menu(turn, main*0).any())

    def test_held_outcomes_never_enter_forecast(self):
        state = np.zeros((16, 48), dtype=np.int16)
        state[:, 0:2] = 1
        state[:, 2] = np.arange(16)%2
        state[:, 3] = 2
        state[:, 14] = 1
        n = np.full(8, 2)

        def run(sign):
            games = [(np.array([i/16, .4]), sign if i%2 == 0 else -1,
                      state[2*i:2*i+2, [2, 1]]) for i in range(8)]
            return compare(games, state, n, 2)

        a, start, y, before = run(-1)
        b, _, w, after = run(1)
        self.assertTrue(start.all())
        self.assertEqual(len(y), 8)
        np.testing.assert_array_equal(a, b)
        np.testing.assert_array_equal(y, -w)
        np.testing.assert_array_equal(before, after)
        np.testing.assert_array_equal(before[::2,0], np.arange(4)/8)

    def test_brier_is_choice_weighted_with_paired_cluster_draws(self):
        # Turn is right twice on the first registration, wrong once on the second.
        result = paired(np.array([0,0,1]), np.ones(3),
                        np.array([[0,-1,1,1], [0,-1,1,1], [0,1,-1,1]]),
                        np.array([[2,0], [0,2]]))
        self.assertEqual(result['brier']['frozen'], .25)
        self.assertEqual(result['brier']['turn'], 1/3)
        np.testing.assert_allclose(result['contrasts']['turn-ordinary'], [-1/3, -.95, .95])


if __name__ == '__main__':
    unittest.main()
