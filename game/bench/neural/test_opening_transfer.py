from pathlib import Path
import sys
import unittest
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from opening_transfer import evaluate


class TransferTest(unittest.TestCase):
    def test_only_strict_improvements_at_matched_queries_can_switch(self):
        rows = [(i, slot, [0, int(slot == 1)], slot < 2)
                for slot in range(4) for i in range(0, 430, 3)]
        entries = [(r[1], r[0]) for r in rows if r[3]]
        q = dict(gae=np.zeros(288), one=np.ones(288), two=-np.ones(288))
        result = evaluate(rows, entries, q)
        self.assertEqual(result['heads']['gae']['changed'], 0)
        self.assertEqual(result['disagree'], 288)
        self.assertEqual(result['two_minus_gae']['paired95_pp'], [25., 25.])
        with self.assertRaisesRegex((RuntimeError, ValueError, AssertionError), 'query order'):
            evaluate(rows, entries[::-1], q)


if __name__ == '__main__':
    unittest.main()
