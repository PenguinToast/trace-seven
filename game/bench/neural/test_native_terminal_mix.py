"""The terminal blend may alter only the actor targets of an accepted batch."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import terminal_mix
from test_second_value import games


class TerminalBoundary(unittest.TestCase):
    def test_first_pass_inputs_are_paired_except_for_advantages(self):
        source = games()
        base, _, rollout, old, choices, _ = native._prepare_credit(*source)
        mixed, _, replay, actual, current, info = native._terminal_credit(native._prepare_credit(*source), source[2])
        self.assertEqual((current, replay.digest()), (choices, rollout.digest()))
        self.assertEqual(info['baseline_behavior_sha256'], old.hexdigest())
        self.assertNotEqual(actual.digest(), old.digest())
        self.assertEqual(native._hash_behavior(mixed, {}).digest(), actual.digest())
        for a, b in zip(base, mixed, strict=True):
            np.testing.assert_array_equal(a.returns, b.returns)
            for i, row in enumerate(a.rows):
                if row[1] == 1:
                    self.assertEqual(a.advantages[i], b.advantages[i])
                else:
                    self.assertAlmostEqual(b.advantages[i], .9*float(a.advantages[i]) +
                                           .1*(a.result - a.behavior[i][1]), places=6)

    def test_critic_mutation_fails_before_staging(self):
        source = games()
        original = terminal_mix.adjust

        def alter(sequences, *rest):
            report = original(sequences, *rest)
            sequences[0].returns[0] += .1
            return report

        with patch.object(terminal_mix, 'adjust', alter), self.assertRaisesRegex(ValueError, 'ordinary PPO inputs'):
            native._terminal_credit(native._prepare_credit(*source), source[2])


if __name__ == '__main__':
    unittest.main()
