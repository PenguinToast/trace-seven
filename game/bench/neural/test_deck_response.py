"""Keep the list sensitivity experiment independent of deal and width changes."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from deck_response import alternatives, check_swap


class RegisteredCards(unittest.TestCase):
    def test_only_matching_identity_format_and_both_sizes_are_eligible(self):
        a = dict(side='runner', identity='r', format='open', cards=dict(a=2, b=2))
        far = dict(a, cards=dict(c=2, d=2))
        eligible = dict(a, cards=dict(a=1, c=3))
        pick = alternatives([a, dict(far, identity='s'), dict(far, format='standard'),
                             dict(far, cards=dict(c=4)), dict(far, cards=dict(c=2, d=3)), eligible])
        self.assertEqual(pick(0), (5, 3))
        self.assertEqual(pick(1), (1, 0))

    def test_other_hand_features_actions_and_labels_must_match(self):
        row = np.zeros(52+3*33+2*36, dtype=np.int16)
        row[:4] = [3, 2, -1, 0]
        row[-3:] = -1
        board = row[52:52+3*32].reshape(3, 32)
        board[:, 0] = [2, 5, 11]
        board[:, 1] = [1, 2, 4]
        board[:, 4] = [3, 2, 1]
        alt = row.copy()
        alt[84] = 6
        check_swap(row, alt, 0, 2)
        for word in (5, 52, 86, 88, 116, 148, -1):
            changed = alt.copy()
            changed[word] += 1
            with self.subTest(word=word), self.assertRaises(ValueError):
                check_swap(row, changed, 0, 2)
        with self.assertRaises(ValueError):
            check_swap(row, alt, 0, 1)


if __name__ == '__main__':
    unittest.main()
