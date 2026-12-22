"""E1295. Ensure every first-click branch keeps the same opportunities."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from delayed_state import CHANGES, Decisions, opening, verify
from test_plan_actions import item, opening as root


def frame(turn, credits, **options):
    data = item(turn, **options)
    row = np.frombuffer(data['row'], dtype='<i2').copy()
    row[4+5] = credits
    return dict(side='runner', row=row.tobytes())


class DelayedState(unittest.TestCase):
    def start(self, future):
        d = Decisions([root(future), None], [4, 5])
        for arm in (0, 1):
            d.observe(0, arm, 1, frame(4, 2), 1-arm, sha256(b'root'))
            d.observe(1, arm, 0, frame(4, 6), 0, None)
        return d

    def test_immediate_singleton_and_two_distinct_later_openings(self):
        d = self.start([[.5, .4], [.3]])
        d.observe(0, 0, 2, dict(side='corp'), 0, None)
        rows = [frame(4, 5, kinds=(10,)), frame(4, 7), frame(5, 2, phase=3), frame(5, 8),
                frame(5, 9), frame(6, 6, kinds=(8,)), frame(7, 11), frame(8, 14)]
        for tick, row in enumerate(rows, start=3):
            d.observe(0, 0, tick, row, 0, None)
        d.observe(0, 1, 2, frame(5, 3), 0, None)
        data, results = d.finish()
        self.assertEqual(opening(data)['root'][0, CHANGES.index(5)], 2)
        self.assertEqual(results['turns'][0].tolist(), [[4, 5, 7], [5, 5, 0]])
        self.assertEqual(results['ticks'][0].tolist(), [[3, 6, 9], [2, 2, 0]])
        self.assertEqual(results['states'][0, :, :, CHANGES.index(5)].tolist(), [[5, 8, 11], [3, 3, 0]])
        self.assertEqual(results['terminal'][0].tolist(), [[False]*3, [False, False, True]])
        self.assertFalse(any(v[1].any() for v in results.values()))
        results['states'][0, 1, 0, 2] += 1
        with self.assertRaisesRegex(ValueError, 'one tick'):
            verify(results, data, d.roots)

    def test_skip_a_round_without_duplicating_the_next_opening(self):
        # E1238 fills two horizon values when one voluntary opening skips a
        # round. E1295 takes distinct actual openings even in those games.
        d = self.start([[.4, .4], []])
        d.observe(0, 0, 2, frame(6, 4), 0, None)
        d.observe(0, 0, 3, frame(6, 7), 0, None)
        data, results = d.finish()
        self.assertEqual(results['turns'][0].tolist(), [[6, 6, 0], [0, 0, 0]])
        self.assertEqual(results['terminal'][0].tolist(), [[False, False, True], [True]*3])
        results['terminal'][0, 1, 1] = False
        with self.assertRaisesRegex(ValueError, 'coverage'):
            verify(results, data, d.roots)

    def test_end_after_one_prompt_or_card_without_another_main(self):
        d = self.start([[], []])
        d.observe(0, 0, 2, frame(4, 3, phase=3), 0, None)
        d.observe(0, 1, 2, frame(4, 3), 1, None)
        data, results = d.finish()
        self.assertEqual(results['terminal'][0].tolist(), [[False, True, True]]*2)
        results['turns'][0, 0, 1] = 5
        with self.assertRaisesRegex(ValueError, 'absent'):
            verify(results, data, d.roots)

    def test_disallow_privileged_singleton_or_nonmain_observations(self):
        for options in (dict(phase=3), dict(kinds=(8,))):
            d = self.start([[], []])
            with self.assertRaisesRegex(ValueError, 'privileged'):
                d.observe(0, 0, 2, frame(4, 9, hidden=True, **options), 0, None)


if __name__ == '__main__':
    unittest.main()
