import unittest
from types import SimpleNamespace

from ppo_shapes import estimate, exact_stages, verify


class ShapeTests(unittest.TestCase):
    def test_only_fit_round_can_select_shapes_and_only_hits_pay_padding(self):
        train = [(4, 5, 3), (4, 6, 4), (4, 10, 5)]
        future = [(4, 5, 3), (4, 10, 5), (4, 10, 5), (2, 5, 3)]
        row = estimate([train, future], 4, 1, 4, 4)
        self.assertEqual(row['plan'], [(4, 8, 4)])
        self.assertEqual((row['hits'], row['tail_batches'], row['batches']), (1, 1, 4))
        self.assertAlmostEqual(row['board_extra'], 12 / 110)
        self.assertAlmostEqual(row['action_extra'], 4 / 58)
        self.assertEqual(estimate([train, future], 4, 3, 1, 1)['board_extra'], 0)

    def test_exact_graph_boundaries_use_only_fit_shapes_and_skip_tails(self):
        fit = [(4, 8, 2), (4, 8, 2), (4, 5, 3)]
        held = [(4, 8, 2), (4, 7, 3), (4, 9, 2), (2, 8, 2), (4, 9, 4)]
        first = exact_stages([fit, held], 4, 1)
        rows = first['stages']
        self.assertEqual((first['batches'], first['tail_batches']), (5, 1))
        self.assertEqual(rows['whole']['hits'], 1)
        self.assertEqual(rows['cross']['hits'], 2)
        self.assertEqual(rows['fixed']['hits'], 4)
        self.assertEqual(rows['readout']['hits'], 2)
        self.assertAlmostEqual(rows['readout']['menu_fraction'], 16/48)
        future = exact_stages([fit, held, [(4, 9, 4)] * 100], 4, 1)['stages']
        self.assertEqual([v['plan'] for v in rows.values()], [v['plan'] for v in future.values()])
        with self.assertRaises(ValueError):
            exact_stages([fit, [(5, 7, 1)]], 4, 1)

    def test_uneven_last_block_must_match_archived_allocation_and_real_sizes(self):
        a = SimpleNamespace(rows=[(3, 4), (4, 1), (6, 2)])
        b = SimpleNamespace(rows=[(2, 3)])
        batches = [[(a, 0), (b, 0)], [(a, 2)]]
        logged = dict(steps=dict(allocated=6, live=4), board=dict(allocated=28, live=15),
                      actions=dict(allocated=20, live=10))
        self.assertEqual(verify(batches, 2, logged), [(4, 4, 4), (2, 6, 2)])
        with self.assertRaises(ValueError):
            verify([[(a, 0)], [(a, 2), (b, 0)]], 2, logged)
        logged['actions']['live'] += 1
        with self.assertRaises(ValueError):
            verify(batches, 2, logged)
