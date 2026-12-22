"""Checks for the E1333 two-turn clock, hidden-world boundary and pairing."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_execution as e


def frame(turn=4):
    words = np.zeros(52+33+2*36, dtype=np.int16)
    words[:5] = [1, 2, -1, 0, 1]
    words[6] = turn
    words[-1] = -1
    words[84:-1].reshape(2, 36)[:, 1] = [3, 7]
    return words


class Execution(unittest.TestCase):
    def test_reply_before_the_next_action_phase_and_skipped_rounds(self):
        for depth in (1, 2):
            self.assertFalse(e.expires(depth-1, depth, True))
            self.assertFalse(e.expires(depth, depth, False))
            self.assertTrue(e.expires(depth, depth, True))
            self.assertTrue(e.expires(depth+1, depth, False))

    def test_same_forecast_changes_only_execution_duration(self):
        item = dict(moves=[10, 3], greedy=10, paths=[[.1, .2], [.8, -.2]])
        self.assertEqual(e.selection('first', item), (3, 0))
        self.assertEqual(e.selection('current', item), (3, 1))
        self.assertEqual(e.selection('both', item), (3, 2))
        self.assertEqual(e.selection('sample', item), (10, 0))
        # A tie still executes the first plan. Missing evidence executes neither.
        item['paths'][1] = [.2, .1]
        self.assertEqual(e.selection('both', item), (10, 2))
        item['paths'][1][0] = None
        for arm in e.DEPTH:
            self.assertEqual(e.selection(arm, item), (10, 0))

    def test_local_observations_determine_the_move(self):
        key = e.seed('a', 3, 4, 'plan', 1, False)
        a, b = e.Race(key), e.Race(key)
        x, y = frame(), frame()
        y[84:-1] = x[84:-1].reshape(2, 36)[::-1].reshape(-1)
        scores = np.array([.1, -.8])
        for _ in range(20):
            self.assertEqual(e.address(a, x), e.address(b, y))
            i = a.choose(dict(row=x), scores)
            j = b.choose(dict(row=y), scores[::-1])
            self.assertEqual(e.labels(x)[i], e.labels(y)[j])
        self.assertNotEqual(e.address(a, x), e.address(e.Race(key), x))
        z = frame(5)
        self.assertEqual(e.address(a, z), e.address(e.Race(key), z))
        z[-1] = 0
        with self.assertRaises(ValueError):
            a.choose(dict(row=z), scores)

    def test_missing_paths_never_count_as_matches(self):
        real = [(0, 'x', 'a', 'b'), (1, 'y', 'a', 'a')]
        paths = [dict(x='b', y='a'), dict(x='a')]
        self.assertEqual(e.agreement(paths, real), [[2, 2, 1, 1], [2, 1, 1, 1]])

    def test_no_divergence_allowed_outside_the_intervention(self):
        observed = [('a', 0, 'ordinary')]
        with self.assertRaises(ValueError):
            e.divergence(observed, [('b', 0, 'same')], {}, {})
        with self.assertRaises(ValueError):
            e.divergence(observed, [('a', 1, 'ordinary')], {}, {})
        self.assertEqual(e.divergence(observed, [('a', 1, 'next')], {}, {}), [0, 'ordinary', 'next'])


if __name__ == '__main__':
    unittest.main()
