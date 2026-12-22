"""Check E1279 against direct lambda returns and hand-computed block membership."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_credit as credit


def tape(position, turn, kind, values, outcome=1):
    v = np.asarray(values, np.float32)
    # Compute exactly as a backwards lambda return, independent of the
    # forward increment partition and the TD recurrence being tested.
    def returns(decay):
        target = outcome
        answer = np.empty(len(v))
        for i in range(len(v)-1, -1, -1):
            answer[i] = target
            target = (1-decay)*float(v[i]) + decay*target
        return answer
    return np.column_stack((position, turn, kind, v, returns(.8)-v, returns(.95))).astype(np.float32)


class OpeningCredit(unittest.TestCase):
    def test_intervening_actions_and_later_rounds_conserve_advantage(self):
        # A reactive choice before the first main cannot earn credit for it.
        data = tape([0, 2, 11, 12, 13, 31, 70], [2, 2, 2, 2, 2, 3, 5],
                    [2, 0, 1, 0, 2, 0, 0], [.8, .5, 0., .25, 0., .5, -.5])
        terms, links, counts = credit.decompose(data, 1, 71)
        self.assertEqual(len(terms), 3)
        expected = np.array([-.5, -.25*.8**2, .25*.8, .5*.8**3, -.8**4, 1.5*.8**5])
        np.testing.assert_allclose(terms[0, :6], expected)
        np.testing.assert_allclose(terms[0, 6:9], [expected[1]+expected[4]+expected[5], *expected[2:4]])
        np.testing.assert_allclose(terms[:, -1], data[[1, 5, 6], 4])
        np.testing.assert_allclose(terms[:, -2], terms[:, 1:6].sum(1))
        np.testing.assert_allclose(terms[:, -3], terms[:, 4:6].sum(1))
        np.testing.assert_allclose(links, [[4, .8**4, .8**4*terms[1, -1], terms[0, -1]]])
        np.testing.assert_array_equal(counts, [[1, 1, 1], [0, 0, 0]])

    def test_next_round_reactive_window_precedes_the_next_main(self):
        data = tape([1, 3, 6], [1, 2, 2], [0, 2, 0], [0., 0., .5])
        terms, links, _ = credit.decompose(data, 1, 7)
        self.assertEqual(terms[0, credit.GROUPS.index('corp_turn')], 0.)
        self.assertAlmostEqual(terms[0, credit.GROUPS.index('corp_turn_all')], .8*.5)
        self.assertAlmostEqual(terms[0, credit.GROUPS.index('next_round')], .8*.5+.64*.5)
        self.assertAlmostEqual(links[0, 2], .64*.5)

    def test_singletons_move_block_boundaries_without_discounting(self):
        data = tape([14, 17, 20, 62, 63, 65], [0, 0, 1, 1, 2, 2], [0]*6, [0]*6)
        terms, links, counts = credit.decompose(data, 1, 66)
        np.testing.assert_allclose(terms[:, -1], [.8**5, .8**3, .8])
        np.testing.assert_allclose(links[:, 1], [.64, .64])
        np.testing.assert_array_equal(counts, [[3, 0, 2], [2, 0, 1]])

    def test_sign_change_from_suffix_and_clustered_summaries(self):
        data = tape([0, 1, 2], [1, 2, 2], [0]*3, [0., -.25, 0.])
        stats = credit.totals(data, 1, 3)
        result = credit.report(np.tile(stats, (4, 430, 1)), draws=10)
        self.assertEqual(result['openings'], 3440)
        self.assertEqual(result['adjacent'], result['adjacent_reversals'])
        self.assertEqual(result['reversals']['later_rounds'], 1720)
        estimates = result['scores']
        self.assertAlmostEqual(sum(estimates[name]['cross_share']['estimate'] for name in credit.TERMS), 1.)
        np.testing.assert_allclose(estimates['later_rounds']['reversal_rate']['ci95'], [.5, .5])
        self.assertFalse(credit.reversals(.25, .250000001))
        self.assertFalse(credit.reversals(0., .1))

    def test_reject_corrupt_clocks_and_returns(self):
        data = tape([1, 3], [1, 2], [0, 0], [0., .2])
        for column, value in enumerate([1, 0, -1, 2, .301, -1]):
            broken = data.copy()
            broken[1, column] = value
            with self.subTest(column=column), self.assertRaises(ValueError):
                credit.decompose(broken, 1, 4)
        # All reactions and no voluntary main menu produce no opening.
        data[:, 2] = 2
        self.assertEqual(credit.decompose(data, 1, 4)[0].shape[0], 0)


if __name__ == '__main__':
    unittest.main()
