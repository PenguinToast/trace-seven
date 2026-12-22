"""Tests for four distinct baselines and the reverse assignment on GPU B."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_growth import compare, estimate
from circuit_rule import LANES, MID, ROUNDS, SEEDS
from scorecard import Deal
from pooled_growth import against_control, periods, pool


def games(results):
    return dict(games=[Deal((), (), (), {('net', 'hard'): 'corp' if r else 'runner',
                                        ('hard', 'hard'): 'runner'}) for r in results])


class Gains(unittest.TestCase):
    def test_two_learners_share_the_same_hard_game_on_each_opening(self):
        rows = {job: {(lane, ROUNDS): games([0, 1, 1, 0]) for lane in LANES} for job in SEEDS}
        gap = against_control(rows, 'corp', ('hard',))
        self.assertEqual(gap, estimate([[0, 1, 1, 0]]*2, 1) | {'net_by_grid': [4, 4]})
        rows[next(iter(rows))][LANES[0], ROUNDS]['games'][1].winners['hard', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'control'):
            against_control(rows, 'corp', ('hard',))

    def test_midpoint_controls_exclude_later_panels(self):
        rows = {job: {(lane, MID): games([1, 1, 1, 0]) for lane in LANES} for job in SEEDS}
        self.assertEqual(against_control(rows, 'corp', ('hard',), age=MID)['pp'], 75)
        for grid in rows.values():
            grid.update({(lane, ROUNDS): games([0, 0, 0, 1]) for lane in LANES})
        self.assertEqual(against_control(rows, 'corp', ('hard',))['pp'], 25)
        self.assertEqual(against_control(rows, 'corp', ('hard',), age=MID)['pp'], 75)

    def test_halves_keep_the_joint_midpoint_and_within_opening_covariance(self):
        # Reversing all the first-half gains makes second minus first exactly -2 times first.
        first = [[2, 0, -2, 1], [1, 1, 0, 2]]
        reversal = periods(first, [[0]*4]*2, 2)
        self.assertEqual(reversal['second'], estimate([[-x for x in g] for g in first], 2))
        self.assertEqual(reversal['second_minus_first'], estimate([[-2*x for x in g] for g in first], 2))
        steady = periods(first, [[x*2 for x in g] for g in first], 2)
        self.assertEqual(steady['first'], steady['second'])
        self.assertEqual(steady['second_minus_first']['pp'], 0)
        self.assertIsNone(steady['second_minus_first']['paired95_pp'])
        with self.assertRaises(ValueError):
            periods(first, [g[:-1] for g in first], 2)

    def test_pooling_two_identical_changes_keeps_the_same_opening_uncertainty(self):
        def group():
            return [dict(job=j, hard=2, start=1, end=3, gains=[0, 1, 0, 1]) for j in SEEDS]

        arms = dict(base=group(), fast=group())
        pooled = pool(arms, ('past',))
        self.assertEqual((pooled['games'], pooled['start'], pooled['end']), (16, 4, 12))
        self.assertEqual(pooled['gain']['paired95_pp'], estimate([[0, 1, 0, 1]]*2, 1)['paired95_pp'])
        arms['fast'].reverse()
        with self.assertRaisesRegex(ValueError, 'grid'):
            pool(arms, ('past',))

    def test_own_start_and_swapped_assignment(self):
        a, b = SEEDS
        origin = ((1, 1, 0, 0), (0, 0, 1, 0), (1, 0, 0, 0), (1, 1, 1, 0))
        current = ((1, 1, 0, 0), (0, 1, 1, 0), (0, 1, 1, 1), (0, 1, 1, 0))
        rows = {job: {(lane, age): games(source[2*i+j])
                      for j, lane in enumerate(LANES) for age, source in ((0, origin), (240, current))}
                for i, job in enumerate((a, b))}
        score = compare(rows, 'corp', ('hard',), 240, 2.)
        self.assertEqual(score['base']['start'], 5)
        self.assertEqual(score['fast']['start'], 2)
        self.assertEqual(score['base']['end'], score['fast']['end']-1)
        self.assertEqual(score['fast']['gain']['net_by_grid'], [1, 2])
        self.assertEqual(score['base']['gain']['net_by_grid'], [0, -1])
        self.assertEqual(score['fast']['gain_pp_per_mean_gpu_hour'], 18.75)
        self.assertEqual(score['difference_in_gains'], estimate([[0, 1, 0, 0], [0, 1, 1, 1]], 1))
        import relay_rule
        later = dict(zip(relay_rule.SEEDS, rows.values(), strict=True))
        report = compare(later, 'corp', ('hard',), 240, 2., rule=relay_rule)
        self.assertEqual(report['difference_in_gains'], score['difference_in_gains'])
        self.assertEqual([r['seed'] for r in report['fast']['per_learner']], [1429, 1433])
        rows[b]['lane0', 240]['games'].pop()
        with self.assertRaises(ValueError):
            compare(rows, 'corp', ('hard',), 240)

    def test_cluster_rivals_and_both_rates_by_opening(self):
        scores = estimate([[0, 3, 0, 3], [3, 0, 3, 0]], 3)
        singles = estimate([[0, 1, 0, 1], [1, 0, 1, 0]], 1)
        self.assertAlmostEqual(scores['pp'], 50)
        self.assertAlmostEqual(scores['paired95_pp'][1], singles['paired95_pp'][1])
        self.assertIsNone(estimate([[0, 0], [0, 0]], 1)['paired95_pp'])
        with self.assertRaises(ValueError):
            estimate([[0, 1], [0, 1, 1]], 1)


if __name__ == '__main__':
    unittest.main()
