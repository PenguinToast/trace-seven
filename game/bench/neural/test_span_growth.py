"""Control reuse, clustered differences and deck sensitivity in the long Scratch curves."""
from math import sqrt
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scorecard import Z
from span_growth import growth, paired, span
from span_transcripts import accepted
from test_span_results import panels


class SpanGrowthTests(unittest.TestCase):
    def test_repeat_detection_counts_the_accepted_tape_once_per_deal_even_after_repair(self):
        first = dict(deal=0, digest='a'*64, winner='runner', steps=80, passes=20)
        second = dict(first, deal=1)
        audit = dict(checked=[first, second], disputed=[1], replayed=[1])
        rows = list(accepted(audit, 2))
        self.assertEqual((len(rows), len(set(rows))), (2, 1))
        second['digest'] = 'b'*64
        self.assertEqual(len(set(accepted(audit, 2))), 2)
        second['deal'] = 0
        with self.assertRaisesRegex(ValueError, 'repeated deal'):
            list(accepted(audit, 2))

    def test_slope_uses_the_same_midpoint_twice_and_separate_grid_variances(self):
        # Only the middle checkpoint wins. Late gains exactly negate early gains.
        grids = [[(0, 2, 0, 1)]*k + [(0, 0, 0, 1)]*(144-k) for k in (96, 72)]
        summary = paired(grids, 1)
        center = -100*(2/3 + .5)
        half = 100*Z*sqrt((2/9 + .25)/143)
        slope = summary['late_minus_early']
        self.assertAlmostEqual(slope['pp'], center)
        self.assertAlmostEqual(slope['paired95_pp'][0], center-half)
        self.assertAlmostEqual(slope['paired95_pp'][1], center+half)
        self.assertIsNone(summary['full']['paired95_pp'])
        self.assertEqual(summary['vs_hard_control']['pp'], -100)
        for copies, lanes in ((3, 2), (1, 1)):
            repeated = [[(p*copies, m*copies*lanes//2, e, h*copies) for p, m, e, h in grid]
                        for grid in grids]
            result = paired(repeated, copies, lanes=lanes)
            self.assertAlmostEqual(result['late_minus_early']['paired95_pp'][0], center-half)
            self.assertEqual(result['openings'], 288)

    def test_unequal_windows_use_actual_budgets_and_one_control_per_opening(self):
        import switch_results as switch
        # Move both endpoint gains into the second window of 24 updates.
        raw = panels()[0]
        grid = {'direct': raw['direct']}
        for lane in switch.base.LANES:
            grid[lane+'-16'] = raw['direct']
            grid[lane+'-40'] = raw['lane0-240']
        source = dict.fromkeys(switch.SEEDS, grid)
        result = dict(pooled=dict(gpu_seconds=14400),
                      summary=[dict(seat='runner', opponent='transfer', games=1728,
                                    direct=0, at16=0, at40=1152, hard_control=864)])
        report = growth(result, source, dict.fromkeys(source, 1800), study=switch)
        row, = report['rows']
        self.assertEqual(row['wins'], dict(direct=0, at16=0, at40=1152, hard_control=432))
        self.assertEqual((row['openings'], len(row['by_seed'])), (288, 4))
        self.assertEqual(report['games_per_child'], dict(early=6912, late=10368, full=17280))
        self.assertAlmostEqual(row['late']['pp_per_10k_games'], 200/3*10000/10368)
        self.assertAlmostEqual(row['late']['pp_per_gpu_hour'], 200/3/.75)

    def test_sibling_opposition_and_repeated_identities_on_a_paired_grid(self):
        source = {name: panels()[0] for name in span.SEEDS}
        for scores in source.values():
            for _, deals in scores.values():
                for deal in deals:
                    c, r = deal.identities
                    deal.identities = (c, 'shared' if r in ('r0', 'r1') else r)
        result = dict(pooled=dict(gpu_seconds=28800),
                      summary=[dict(seat=seat, opponent='transfer', games=1728, direct=0,
                                    at120=576, at240=576, hard_control=864) for seat in ('runner', 'corp')])
        report = growth(result, source, dict.fromkeys(source, 5400))
        runner, corp = report['rows']
        self.assertEqual({v['family'] for v in report['lineup'].values() if v['identity'] == 'shared'},
                         {'dev-runner-1', 'dev-runner-2'})
        self.assertEqual((runner['baseline_games'], runner['child_games']), (864, 1728))
        self.assertEqual(runner['wins']['hard_control'], 432)
        self.assertEqual(runner['by_parent']['span-a']['openings'], 144)
        self.assertAlmostEqual(runner['by_seed']['769']['late']['pp'], 200/3)
        self.assertAlmostEqual(runner['by_seed']['773']['late']['pp'], -200/3)
        self.assertIsNone(runner['late']['paired95_pp'])
        self.assertAlmostEqual(runner['early']['pp_per_gpu_hour'], (100/3)/.75)
        self.assertAlmostEqual(runner['full']['pp_per_gpu_hour'], (100/3)/2)
        own = runner['sensitivity']['own']
        self.assertEqual(own['identities']['shared']['omit_pp']['full'],
                         corp['sensitivity']['opposing']['identities']['shared']['omit_pp']['full'])
        self.assertEqual((len(own['families']), len(own['identities'])), (12, 11))
        shared = own['identities']['shared']
        self.assertEqual(shared['openings'], 48)
        self.assertEqual(shared['pp']['full'], 25.)
        self.assertEqual(shared['omit_pp']['full'], 35.)
        result['pooled'] = None
        self.assertIsNone(growth(result, source, {})['rows'][0]['full']['pp_per_gpu_hour'])
        result['summary'][0]['at240'] -= 1
        with self.assertRaisesRegex(ValueError, 'counts'):
            growth(result, source, {})
        source['span-b']['direct'][1][0].lists = ('changed', 'list')
        with self.assertRaisesRegex(ValueError, 'lineup'):
            growth(result, source, {})


if __name__ == '__main__':
    unittest.main()
