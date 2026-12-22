"""Check information boundaries, tie handling and exact plan simulation budgets."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_screen as race


class PlanScreen(unittest.TestCase):
    def test_eliminated_plans_and_unused_environment_cannot_vote(self):
        early, late = np.full((2, 4, 4), np.nan)
        early[:, 0] = early[:, 3] = [.2, .3, -.1, .1]
        late[:2, 0] = late[:2, 3] = [.2, .3]
        late[:2, 1] = [.9, -.9]
        self.assertEqual(race.select(early, late, (0, 3), 1), (0, [0, 1]))
        # When the two survivors tie, preserve the original plan order.
        late[:2, 1] = [.2, 0.]
        late[:2, 0] = late[:2, 3] = [.1, .2]
        self.assertEqual(race.select(early, late, (0, 3), 1)[0], 0)
        with self.assertRaisesRegex(ValueError, 'scenario'):
            race.select(early, late, (0, 3), 3)

    def test_nominal_budget_and_short_terminal(self):
        first = np.zeros((4, 4))
        first[1:3] = .5
        late = np.zeros_like(first)
        late[3] = 1
        late[2] = .4
        costs = np.repeat([1., 2.], 16).reshape(2, 4, 4)
        values = np.stack([first, late])
        decisions, steps = race.allocate(values, costs)
        np.testing.assert_array_equal(steps, [0, 16, 16, 16, 16, 32])
        np.testing.assert_array_equal(decisions[1:].argmax(1), [1, 3, 2, 0, 3])
        # The winning survivor uses each scenario in three of four assignments.
        costs[1, 2, 3] = 1
        _, reduced = race.allocate(values, costs)
        np.testing.assert_array_equal(steps-reduced, [0, 0, .5, .75, 0, 1])

    def test_assignment_average_and_fallback(self):
        first = np.zeros((4, 4))
        late = np.zeros_like(first)
        late[1, 1] = 1
        values = np.stack([first, late])
        decisions, _ = race.allocate(values, np.ones_like(values))
        np.testing.assert_array_equal(decisions[3], [.25, .75, 0., 0.])
        fallback, steps = race.allocate(None, None)
        np.testing.assert_array_equal(fallback, np.tile([.5, .5, 0, 0], (len(race.NAMES), 1)))
        self.assertFalse(steps.any())


if __name__ == '__main__':
    unittest.main()
