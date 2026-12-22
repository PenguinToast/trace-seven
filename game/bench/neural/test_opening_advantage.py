"""Verify actor-only horizon changes on actual seat sequences, including padded blocks."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_surrogate
import learning
import opening_advantage as delayed
from test_fork_update import history


class OpeningCredit(unittest.TestCase):
    def test_horizon_crosses_skips_and_forced_reactions_without_relabeling_them(self):
        for scope, expected in (('opening', [1, 4, 16]), ('main', [1, 2, 4, 5, 16])):
            for delay in (1, 2):
                seq = history(17, -1)
                corp = history(4, 1)
                for row in corp.rows:
                    row[4] = 0
                for i, row in enumerate(seq.rows):
                    row[6] = 2 if i < 3 else 3 if i < 6 else 5
                    if i in (0, 3):
                        row[1:3] = 1, 0
                    if 6 <= i < 16:
                        row[8] = 1
                learning.credit(seq, .8, .95)
                before = seq.advantages.copy()
                other = corp.advantages.copy()
                values = seq.returns.copy()
                for k in expected:
                    before[k] = fork_surrogate.target(seq, k, delay)-seq.behavior[k][1]
                n = delayed.apply([corp, seq], delay, scope)
                self.assertEqual(n, len(expected))
                np.testing.assert_array_equal(seq.advantages, before)
                np.testing.assert_array_equal(seq.returns, values)
                np.testing.assert_array_equal(corp.advantages, other)

    def test_blend_and_decline_entire_rollout_if_a_later_history_is_invalid(self):
        seq, invalid = history(5, 1), history(4, -1)
        ordinary = seq.advantages.copy()
        invalid.rows[2][6] = 0
        with self.assertRaises(ValueError):
            delayed.apply([seq, invalid], 2, 'main')
        np.testing.assert_array_equal(seq.advantages, ordinary)
        delayed.apply([seq], 2, 'opening', share=0.)
        np.testing.assert_array_equal(seq.advantages, ordinary)
        expected = np.asarray([fork_surrogate.target(seq, k)-seq.behavior[k][1] for k in range(5)])
        delayed.apply([seq], 2, 'opening', share=.25)
        np.testing.assert_allclose(seq.advantages, .75*ordinary+.25*expected, atol=1e-7)


if __name__ == '__main__':
    unittest.main()
