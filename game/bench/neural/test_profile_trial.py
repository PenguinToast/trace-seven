"""Only observation mapping varies within a frozen-policy comparison."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from profile_trial import checked, contrast
from scorecard import FINAL
from test_scorecard import fixtures


class ProfileTest(unittest.TestCase):
    def test_profile_and_checkpoint_are_bound_but_controls_and_deals_stay_fixed(self):
        rows = [dict(row, manual=True) for row in fixtures(6, FINAL, cached=True)]
        compact = [dict(row, manual=True, profiles=dict(net='manual-compact-3-pass'), checkpoint='5'*64)
                   for row in fixtures(6, FINAL, transfer_loss=True, cached=True)]
        full = checked(rows, 6, 'full', '2'*64)
        copy = checked(compact, 6, 'v3-pass', '5'*64)
        scores = list(contrast(full, copy))
        self.assertEqual(len(scores), 10)
        for score in scores:
            self.assertAlmostEqual(score['delta'], 0 if score['opponent'] == 'hard' else -2/3)
        self.assertRaises(ValueError, checked, compact, 6, 'v3', '5'*64)
        self.assertRaises(ValueError, checked, compact, 6, 'v3-pass', '8'*64)
        for field in ('controls', 'deals', 'reference', 'past'):
            different = (dict(copy[0], **{field: None}), copy[1])
            with self.assertRaises(ValueError):
                list(contrast(full, different))
        changed = deepcopy(copy)
        changed[1][0].winners['hard', 'hard'] = 'corp'
        with self.assertRaises(ValueError):
            list(contrast(full, changed))


if __name__ == '__main__':
    unittest.main()
