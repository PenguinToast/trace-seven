"""A saved disagreement can change the expected input digest, never the answers."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from menu_scratch import expectations


class Expectations(unittest.TestCase):
    def setUp(self):
        self.capture = [dict(choices=[0, 1], checked=dict(deal=i, winner='corp', steps=3,
                                                          passes=1, digest='a'*64)) for i in range(2)]
        self.expected = dict(self.capture[1]['checked'], digest='b'*64)

    def test_recheck_requires_every_known_dispute_and_preserves_answers(self):
        rows = deepcopy(self.capture)
        expectations(rows, {'mismatches': [self.expected]}, [1])
        self.assertEqual(rows[0], self.capture[0])
        self.assertEqual(rows[1], dict(self.capture[1], checked=self.expected))
        self.assertEqual(self.capture[1]['checked']['digest'], 'a'*64)
        with self.assertRaises(ValueError):
            expectations(rows, {'mismatches': [self.expected]}, [])

    def test_never_substitute_terminal_evidence_or_allow_missing_games(self):
        for checks in ([], [self.expected]*2, [self.capture[1]['checked']],
                       [dict(self.expected, winner='runner')], [dict(self.expected, deal=0)],
                       [dict(self.expected, steps=4, passes=2)]):
            with self.subTest(receipts=checks), self.assertRaises(ValueError):
                expectations(deepcopy(self.capture), {'mismatches': checks}, [1])


if __name__ == '__main__':
    unittest.main()
