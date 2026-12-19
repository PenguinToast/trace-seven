"""CPU-only E541 uncertainty checks."""
import json
from math import sqrt
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from link_replicates import points
from peer_intervals import intervals, league, report, summarize
from scorecard import Deal, TRANSFER, Z
from test_peer_results import device


def row(gains, opponent='transfer'):
    rivals = TRANSFER if opponent == 'transfer' else (opponent,)

    def panel(wins):
        return [Deal(divmod(i, 12), (), (), {('net', r): 'corp' if i < wins else 'runner' for r in rivals})
                for i in range(144)]

    effect = difference(panel(gains), panel(0), 'corp', rivals)
    return dict(opponent=opponent, games=144*len(rivals), openings=144, rotating=gains*len(rivals),
                gains=gains*len(rivals), losses=0, fixed=0, **points(effect))


class PeerIntervals(unittest.TestCase):
    def test_repeating_each_result_three_times_cannot_shrink_opening_uncertainty(self):
        transfer = intervals([row(72)]*4)
        hard = intervals([row(72, 'hard')]*4)
        self.assertEqual(transfer, hard)
        self.assertAlmostEqual(transfer['openings95_pp'][1], 50 + Z*25/sqrt(143))
        self.assertIsNone(transfer['grid_t95_pp'])

    def test_variability_across_fits_is_separate_from_deal_variance(self):
        result = intervals([row(n) for n in (0, 12, 24, 36)])
        self.assertIsNone(result['openings95_pp'])
        self.assertAlmostEqual(result['pp'], 12.5)
        self.assertAlmostEqual(result['grid_t95_pp'][1], 12.5 + 3.182446305284263*sqrt(5/3)*25/6)
        self.assertAlmostEqual(result['omit_grid_pp'][-1], 100/12)
        self.assertAlmostEqual(result['omit_grid_pp'][0], 100/6)

    def test_variances_add_before_clipping_the_pooled_interval(self):
        grids = [row(143), row(72), row(36), row(72)]
        self.assertEqual(grids[0]['paired95_pp'][1], 100.)
        rates = [r['rotating']/r['games'] for r in grids]
        half = Z * 25 * sqrt(sum(p*(1-p) for p in rates)/143)
        self.assertAlmostEqual(intervals(grids)['openings95_pp'][1], 25*sum(rates)+half)
        grids[1]['paired95_pp'][1] -= 1
        with self.assertRaises(ValueError):
            intervals(grids)

    def test_require_balanced_assignment_and_consistent_counts(self):
        devices = [device(name, seed) for name, seed in zip(league.NAMES, league.SEEDS, strict=True)]
        for i, d in enumerate(devices):
            for r in d['detail']['rows']:
                if r['opponent'] in ('transfer', 'hard'):
                    r.update(row(i+1, r['opponent']))
        with self.assertRaises(ValueError):
            report(summarize(devices[:2], ('ab',)))
        both = json.loads(json.dumps(summarize(devices, ('ab', 'cd'))))
        self.assertEqual(len(report(both)['rows']), 8)
        both['summary'][0]['gains'] += 1
        with self.assertRaises(ValueError):
            report(both)
        with self.assertRaises(ValueError):
            intervals([row(12)]*3 + [dict(row(24), losses=1)])


if __name__ == '__main__':
    unittest.main()
