"""E1262. Distinguish the opening, later clicks, skipped turns and endings."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from plan_actions import Decisions, matched, validate


def item(turn, kinds=(8, 9), *, phase=2, hidden=False):
    state = np.zeros(48, np.int16)
    state[:4] = 1, 1, turn, phase
    state[14] = 3
    actions = np.zeros((len(kinds), 36), np.int16)
    actions[:, 1] = kinds
    row = np.concatenate(([2, len(kinds), -1, 0], state, np.zeros(64), actions.ravel(), [-1, 6 if hidden else -1]))
    return dict(side='runner', row=row.astype('<i2').tobytes())


def opening(future):
    return dict(tick=1, turn=4, actions=[1, 0], digest=sha256(b'root').hexdigest(),
                future=future, scores=[1., 2.])


class PlanActions(unittest.TestCase):
    def start(self, future):
        d = Decisions([opening(future), None], [4, 5])
        for k in (0, 1):
            d.observe(0, k, 0, item(3), 0, None)
            d.observe(0, k, 1, item(4), 1-k, sha256(b'root'))
            d.observe(1, k, 0, item(4), 0, None)
        return d

    def test_only_real_later_main_clicks_count_and_missing_round_need_not_mean_terminal(self):
        d = self.start([[.2], [.4, .4]])
        d.observe(0, 0, 2, item(4, (2, 7)), 1, None)
        d.observe(0, 0, 3, item(4, (10,)), 0, None)
        d.observe(0, 0, 4, item(4, phase=3), 0, None)
        d.observe(0, 0, 5, item(5, (2, 7)), 0, None)
        d.observe(0, 0, 6, item(5, (2, 7)), 0, None)
        d.observe(0, 1, 2, item(6), 1, None)
        rows = d.finish()
        self.assertEqual(rows['kinds'].tolist(), [[9, 8], [0, 0]])
        self.assertEqual(rows['events'].tolist(), [[0, 0, 0, 0, 2, 7], [0, 0, 1, 0, 5, 2], [0, 0, 1, 1, 6, 2]])
        self.assertEqual(rows['counts'].sum(), 3)
        self.assertEqual(rows['counts'][0, 0, 1, 2], 2)
        self.assertEqual(rows['reached'].tolist(), [[True, False], [False, False]])
        self.assertFalse(rows['ended'].any())
        self.assertFalse(rows['ended_any'].any())
        rows['events'][2, 3] = 0
        with self.assertRaisesRegex(ValueError, 'order'):
            validate(rows, d.roots)

    def test_same_turn_continuation_before_the_end(self):
        d = self.start([[], []])
        d.observe(0, 0, 2, item(4), 0, None)
        rows = d.finish()
        self.assertEqual(rows['ended'].tolist(), [[True, True], [False, False]])
        self.assertEqual(rows['ended_any'].tolist(), [[False, True], [False, False]])
        rows['counts'][0, 0, 0, 8] += 1
        with self.assertRaisesRegex(ValueError, 'counts'):
            validate(rows, d.roots)

    def test_both_branches_agree_until_the_decision(self):
        roots = [opening([[], []]), None]
        with self.assertRaisesRegex(ValueError, 'observations'):
            matched(roots, 1, [{0: item(4)}, {0: item(4, (9, 8))}])
        with self.assertRaisesRegex(ValueError, 'observations'):
            matched(roots, 3, [{1: item(3)}, {}])
        matched(roots, 2, [{0: item(4)}, {}])
        for tick, row, move, sig in [(0, item(4), 0, b'root'), (1, item(4, hidden=True), 1, b'root'),
                                     (1, item(4), 1, b'changed'), (1, item(4), 0, b'root'),
                                     (1, item(4, phase=3), 1, b'root')]:
            d = Decisions(roots, [4, 5])
            with self.assertRaises(ValueError):
                d.observe(0, 0, tick, row, move, sha256(sig))


if __name__ == '__main__':
    unittest.main()
