"""Joint trial terms retain unchanged games in every paired denominator."""
import unittest
from unittest.mock import patch

import numpy as np

import list_play_report as study


class Reports(unittest.TestCase):
    def test_full_denominator_and_same_history_validation(self):
        wins = np.zeros((144, 4, 4, 5), dtype=np.int8)
        first = np.full_like(wins, study.PHASES.index('same'))
        wins[:72, :, :, 0] = 1
        with self.assertRaisesRegex(ValueError, 'Winner changed'):
            study.by_phase(wins, first, np.eye(144))
        first[:72, :, :, 1:] = study.PHASES.index('later')
        wins[72:, :, 3, 1] = 1
        first[72:, :, 3, 1] = study.PHASES.index('first')
        result = study.by_phase(wins, first, np.eye(144))
        self.assertEqual(result['transfer']['own']['later']['pp'], 50.)
        self.assertEqual(result['transfer']['own']['same']['games'], 864)
        self.assertEqual(result['hard']['own']['first']['pp'], -50.)
        self.assertEqual(result['hard']['own']['later']['open_only'], 288)

    def test_resort_pairs_before_applying_external_scores(self):
        keys = [((i, j), None) for i in range(12) for j in range(12)]
        own = np.indices((12, 12)).sum(0).ravel() % 2
        cells = {}
        for i in range(144):
            for o in study.run.ORIGINS:
                for f in study.run.FIELD:
                    cells['corp', 143-i, o, f] = {
                        a: dict(winner='corp' if own[i] and n < 2 else 'runner',
                                first=None if n < 2 or not own[i] else dict(phase='first'))
                        for n, a in enumerate(study.run.ARMS)}
        with patch.object(study.variant_transfer.transfer, 'design'):
            a = study.score(cells, list(reversed(range(144))), keys, 'corp', [own, 1-own])
        total = a['effects']['transfer']
        self.assertAlmostEqual(total['slopes']['own']['pp'], 50)
        self.assertLessEqual(total['effects']['own']['adjusted_family95'][0],
                             total['effects']['own']['family95'][0])
        self.assertEqual(a['first_change']['hard']['opposing']['first']['open_only'], 288)


if __name__ == '__main__':
    unittest.main()
