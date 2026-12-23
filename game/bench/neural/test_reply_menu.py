import unittest

import torch

from reply_switch import validate
from reply_menu import proposal, signature
from reply_menu_score import vote


class Menus(unittest.TestCase):
    def test_legal_competitor_ignores_padding_and_keeps_order(self):
        actions = torch.zeros((3, 36), dtype=torch.int32)
        actions[:, 1] = torch.tensor([10, 20, 30])
        pair = proposal(torch.tensor([.2, .9, .4, 8.]), actions, 1)
        self.assertEqual([v[1] for v in pair], [20, 30])

    def test_features_ignore_row_addresses_but_distinguish_sites_and_modes(self):
        action = [0]*36
        initial = signature(action)
        action[2:4] = [12, 14]
        self.assertEqual(signature(action), initial)
        for i in (0, 1, 4, 13, 22):
            other = list(action)
            other[i] = 9
            self.assertNotEqual(signature(other), initial)

    def test_condition_on_how_many_scenarios_match_the_legal_pair(self):
        a, b, c = [42, 1], [1, 3], [5, 1]
        v = vote([a, b], [[a, b], [a, b], [c, b], None], [1., -.4, -1.2, 1.])
        self.assertEqual(v, (1, 1., 1/3, 2, 3, 3))
        self.assertEqual(vote([b, a], [[a, b]]*4, [1.]*4), (1, 0., 0., 0, 4, 0))

    def test_planned_arm_must_take_the_alternative(self):
        a, b = [17, 1], [17, 2]
        self.assertEqual(validate([a, b], [b, a]), 1)
        self.assertEqual(validate(None, None), 0)
        with self.assertRaises(ValueError):
            validate([a, b], [a, b])
        with self.assertRaises(ValueError):
            validate(None, [a, b])

    def test_ties_and_unreached_switch_release(self):
        pair = [[0, 4], [8, 1]]
        self.assertEqual(vote(pair, [pair]*4, [1., 1., -1., -1.]), (1, 0., 0., 4, 4, 4))
        self.assertEqual(vote(None, [pair]*4, [1.]*4), (0, 0., 0., 0, 0, 0))


if __name__ == '__main__':
    unittest.main()
