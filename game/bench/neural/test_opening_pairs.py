from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from opening_pairs import LABEL, proposal, target
from opening_pairs_score import decision_effect, fit, observed, summary


class MatchedOpenings(unittest.TestCase):
    def setUp(self):
        logits = np.array([-.2, .8, .4])
        actions, broad = proposal(logits, f'{LABEL}/menu/0/0')
        self.root = dict(actions=actions, broad=broad, tick=2, turn=target(0, 0),
                         scores=logits.tolist(), digest='f'*64, future=[[.4], [-.2, .6]])
        self.arms = [dict(trace=[[2, 0, a]], ends=[dict(winner=w)], digests=['e'*64])
                     for a, w in zip(actions, ('corp', 'runner'), strict=True)]

    def test_one_terminal_and_one_surviving_branch(self):
        wins, y = observed(self.root, 0, 0, self.arms)
        self.assertEqual(wins, [0, 1])
        np.testing.assert_allclose(y, [.30, -.80, -1.])
        self.arms[1]['trace'][0][0] = 3
        with self.assertRaisesRegex(ValueError, 'history'):
            observed(self.root, 0, 0, self.arms)

    def test_untriggered_kept_and_arm_mismatch_rejected(self):
        same = [deepcopy(self.arms[0]) for _ in range(2)]
        self.assertEqual(observed(None, 0, 0, same), ([0, 0], None))
        same[1]['digests'][0] = 'd'*64
        with self.assertRaisesRegex(ValueError, 'untriggered'):
            observed(None, 0, 0, same)
        self.root['actions'].reverse()
        with self.assertRaisesRegex(ValueError, 'action'):
            observed(self.root, 0, 0, self.arms)

    def test_reverse_and_rescale_do_not_change_contrasts(self):
        rng = np.random.default_rng(1238)
        x, y = rng.normal(size=(12, 5)), rng.normal(size=(12, 3))
        v = rng.normal(size=(8, 5))
        sign = rng.choice([-1, 1], size=(12, 1))
        np.testing.assert_allclose(fit(x, y, v), -fit(3*x*sign, y*sign, -3*v))
        switch, gains = decision_effect(np.array([[1, 0], [0, 1], [1, 0]]),
                                        np.array([0., -1., -2.]), np.array([True, True, False]))
        self.assertEqual(switch.tolist(), [False, True, False])
        self.assertEqual(gains.tolist(), [0, 1, 0])

    def test_held_results_cannot_choose_the_readout(self):
        rows = [(i, slot, [0, 1], True, False, 1., np.ones(3), -np.ones(3))
                for slot in range(4) for i in range(430)]
        original = summary(rows)
        self.assertEqual(original['heads']['terminal']['wins'], 576)
        for i, row in enumerate(rows):
            if row[0] % 3 == 0:
                rows[i] = (*row[:-1], np.ones(3))
        self.assertEqual(original, summary(rows))


if __name__ == '__main__':
    unittest.main()
