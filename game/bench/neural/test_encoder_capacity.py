"""The two verified policies may overlap, but cannot train on stale weights."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from encoder_capacity import duration


class TimelineTests(unittest.TestCase):
    def test_handoff_does_not_remove_tail_or_learner_dependencies(self):
        # A runs 0–8. B can start at 3, finishes at 11. A needs its own
        # save at 8 to restart even though B released the collector at 6.
        rows = [(3., 2., 1., 2.)]*3
        self.assertEqual(duration(rows), 16.)
        self.assertEqual(duration(rows, release=0), 16.)
        self.assertEqual(duration(rows, primary=0), 7.)
        self.assertEqual(duration(rows, learning=0), 12.)

    def test_learning_excludes_the_other_learner(self):
        self.assertEqual(duration([(1., 0., 0., 5.)]*4), 21.)
        self.assertEqual(duration([(1., 0., 0., 5.)]*4, learning=.5), 11.)


if __name__ == '__main__':
    unittest.main()
