"""Common draws and interventions for a frozen two-turn manager."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_execution import Execution
from option_field import Redraw


class RedrawTest(unittest.TestCase):
    def test_keep_opening_prior_for_next_turn_and_preserve_manager_stream(self):
        p = np.log([.95, .02, .02, .01])
        other = np.log([.01, .02, .02, .95])
        changes = drawn_high = 0
        for i in range(500):
            control = Execution(2, str(i))
            arm = Redraw(str(i))
            for turn in (1, 1, 2, 2, 3, 3, 5):
                probs = p if turn == 1 else other
                base = control.decide(turn, probs)
                entry = arm.decide(turn, probs)
                self.assertEqual(base[1:], entry[1:])
                if turn == 2:
                    if previous_turn == 1:
                        changes += entry[0] != base[0]
                        drawn_high += entry[0] == 0
                    else:
                        self.assertEqual(entry[0], previous[0])
                else:
                    self.assertEqual(base, entry)
                previous, previous_turn = entry, turn
        self.assertGreater(drawn_high, 445)
        self.assertTrue(15 < changes < 90)


if __name__ == '__main__':
    unittest.main()
