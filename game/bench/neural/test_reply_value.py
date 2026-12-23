import unittest

import numpy as np

from reply_value import landmark
from reply_value_score import closest, gate, score


class ReplyTest(unittest.TestCase):
    def test_first_main_even_if_forced_and_only_on_exact_next_turn(self):
        frame = dict(branch='actual', main=True, side='runner', turn=4, count=1)
        self.assertTrue(landmark(frame, 3))
        for change in (dict(branch='sample'), dict(main=False), dict(side='corp'), dict(turn=5)):
            self.assertFalse(landmark({**frame, **change}, 3))

    def test_nearest_ties_and_terminal_substitutions(self):
        votes = [True, True, False, True]
        self.assertEqual(closest(0., [-1., -.25, .25, .75], votes), (.5, 2/3))
        self.assertEqual(closest(.99, [-1., -.25, .25, 1.], votes), (0., .5))
        self.assertEqual(closest(0., [-1., 1., 1., -1.], votes), (0., 0.))
        self.assertEqual(closest(None, [0., 0., 0., 0.], votes), (0., 0.))

    def test_revised_opening_uses_its_own_second_turn_and_ties_release(self):
        # Both changes opening from 1 to 9. Mask 12 is column 5.
        row = dict(issue=None, choices=dict(both=9*16+12, release=9*16), starts=[1, 9])
        a = np.zeros((16, 4))
        b = np.zeros_like(a)
        a[9] = [.5, .4, .3, .2]
        b[13] = [0., .1, .1, -.1]
        b[5] = [.1]*4
        opening = dict(one=a, two=np.zeros_like(a))
        self.assertEqual(gate(.5, row, opening, dict(two=b)), (0., .5))
        self.assertEqual(gate(.4, row, opening, dict(two=b)), (1., .5))
        self.assertEqual(gate(None, dict(issue='no-root'), None, None), (0., 0.))

    def test_placebo_integrates_the_same_world_votes_per_start(self):
        q, p = np.array([0., 1.]), np.array([.25, .75])
        x = score(q, p, np.array([0., 1.]), np.array([1., 0.]))
        np.testing.assert_allclose(x['near_vs_shuffled'], [.25, .25])
        np.testing.assert_allclose(x['near_vs_release'], [0., 1.])
        np.testing.assert_allclose(x['near_vs_both'], [1., 0.])


if __name__ == '__main__':
    unittest.main()
