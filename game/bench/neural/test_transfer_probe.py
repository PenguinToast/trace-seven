"""Checks for pre-treatment stratification, matched controls and seed uncertainty."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_probe as probe


def outcome(win, steps=10, reason='points'):
    return dict(steps=steps, winner='runner' if win else 'corp', reason=reason)


def sample():
    # The two control games assign opposite lengths on the same opening.
    rivals = probe.FIELDS['medium_guarded']
    panels = [{(i, r, 'hard'): outcome(i == 0, 10 if i == j else 20)
               for j, r in enumerate(rivals) for i in range(2)} for _ in range(3)]
    for panel in panels:
        for i in range(2):
            for r in rivals:
                panel[i, r, 'net'] = outcome(False, 100)
    panels[1][1, 'medium', 'net'] = outcome(False, 1000, 'flatline')
    panels[2][1, 'medium', 'net'] = outcome(True, 1)
    return panels, rivals


class TransferProbeTest(unittest.TestCase):
    def test_equal_mass_handles_ties_without_ordering_bias(self):
        self.assertEqual(probe.long_weights([1, 4, 9, 2]), [0, 1, 1, 0])
        self.assertEqual(probe.long_weights([4, 4]), [.5, .5])
        self.assertEqual(probe.long_weights([4, 1, 4, 4]), [2/3, 0, 2/3, 2/3])
        with self.assertRaises(ValueError):
            probe.long_weights([1, True])

    def test_only_control_length_selects_a_stratum(self):
        panels, rivals = sample()
        main = probe.contrast(panels, 'runner', rivals, 2)
        cross = probe.contrast(panels, 'runner', rivals, 2, cross=True)
        self.assertEqual(main['all']['gained'], 1)
        self.assertEqual(main['all']['flatline'], -1)
        self.assertEqual(main['all']['pp'], 25)
        self.assertEqual(main['long_minus_short_pp'], 50)
        self.assertEqual(cross['long_minus_short_pp'], -50)
        self.assertEqual(main['all'], cross['all'])
        panels[2][1, 'medium', 'net']['steps'] = 2000
        self.assertEqual(main, probe.contrast(panels, 'runner', rivals, 2))

    def test_changed_control_and_capped_or_nondev_rows_rejected(self):
        panels, rivals = sample()
        panels[2][0, 'medium', 'hard']['steps'] += 1
        with self.assertRaises(ValueError):
            probe.contrast(panels, 'runner', rivals, 2)
        row = dict(index=0, corp='net', runner='hard', outcome=outcome(True), pool='dev')
        for bad in ([row, row], [dict(row, outcome=dict(step_cap=3000))], [dict(row, pool='other')]):
            with self.assertRaises(ValueError):
                probe.games(bad)

    def test_interval_uses_seed_differences_only(self):
        self.assertIsNone(probe.estimate([5., 7.])['across_seed95_pp'])
        stats = probe.estimate([-1, -1, -1, 1, 1, 1])
        self.assertEqual(stats['mean_pp'], 0)
        self.assertAlmostEqual(stats['across_seed95_pp'][1], 2.570581835636305/5**.5)


if __name__ == '__main__':
    unittest.main()
