"""Keep training replicas, rivals and checkpoints paired on each opening."""
from math import sqrt
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import late_growth as growth
from scorecard import FINAL, TRANSFER, Z
from test_late_results import panel


def grids():
    all_panels = {}
    for name in growth.GRIDS:
        run = {k: panel() for k in growth.late.base.PATHS}
        for settings, _ in run.values():
            settings.update(deals=name+'-dev', pool='dev', controls={r: name+r for r in FINAL})
        all_panels[name] = run
    return all_panels


class LateGrowth(unittest.TestCase):
    def test_cluster_both_seeds_and_three_rivals_by_deal(self):
        early = grids()
        for run, n in zip(early.values(), (72, 36), strict=True):
            for label in ('lane0-40', 'lane1-40'):
                for d in run[label][1][:n]:
                    for rival in TRANSFER:
                        d.winners[rival, 'net'] = 'runner'
        growth.validate(dict(early=early))
        row = growth.comparison(dict(early=early), 'runner', TRANSFER)
        self.assertEqual(row['hard_control'], dict(wins=0, games=864))
        self.assertEqual(row['early']['direct']['games'], 864)
        end = row['early']['40']
        self.assertEqual((end['games'], end['wins']), (1728, 648))
        self.assertEqual(end['growth']['by_grid_pp'], [50., 25.])
        self.assertEqual(end['growth']['pp'], 37.5)
        half = Z*50*sqrt((.5*.5 + .25*.75)/143)
        self.assertAlmostEqual(end['growth']['paired95_pp'][0], 37.5-half)

    def test_retained_advantage_cancels_and_reversal_can_exceed_100_points(self):
        arms = dict(early=grids(), late=grids())
        for grid in growth.GRIDS:
            for run, labels in [('late', ('direct', 'lane0-16', 'lane1-16')),
                                ('early', ('lane0-40', 'lane1-40'))]:
                for label in labels:
                    for d in arms[run][grid][label][1][:108]:
                        d.winners['net', 'hard'] = 'runner'
        growth.validate(arms)
        gaps = growth.comparison(arms, 'corp', ('hard',))['late_minus_early']
        self.assertEqual(gaps['direct']['pp'], -75.)
        self.assertEqual(gaps['16']['growth']['pp'], 0.)
        self.assertIsNone(gaps['16']['growth']['paired95_pp'])
        self.assertEqual(gaps['40']['pp'], 75.)
        self.assertEqual(gaps['40']['growth'], gaps['40']['since_16'])
        self.assertEqual(gaps['40']['growth']['pp'], 150.)
        self.assertAlmostEqual(gaps['40']['growth']['paired95_pp'][1], 150+Z*100*sqrt(2*.75*.25/143))

    def test_reject_reused_deals_and_unmatched_openings(self):
        a, b = growth.GRIDS
        early = grids()
        early[b]['direct'][0]['controls'] = early[a]['direct'][0]['controls']
        with self.assertRaisesRegex(ValueError, 'Repeated control'):
            growth.validate(dict(early=early))
        early[b] = early[a]
        with self.assertRaisesRegex(ValueError, 'development grid'):
            growth.validate(dict(early=early))
        late = grids()
        late[b]['lane1-16'][1][5].lists = ('changed', 'deck2')
        with self.assertRaisesRegex(ValueError, 'Unmatched deal'):
            growth.validate(dict(early=grids(), late=late))
        del late[b]['lane1-16']
        with self.assertRaisesRegex(ValueError, 'Missing grid or panel'):
            growth.validate(dict(early=grids(), late=late))


if __name__ == '__main__':
    unittest.main()
