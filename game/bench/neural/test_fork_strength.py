"""Protect the unit of analysis and the device-to-arm crossover."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_strength as s
from scorecard import Deal


def fields():
    def rows(i):
        game = Deal((i, 2), (str(i), 'R'), ('c', 'r'))
        game.winners = {('hard', 'hard'): 'runner', ('net', 'hard'): 'runner'}
        return game

    data = {job: {(lane, 0): dict(games=[rows(i) for i in range(144)], sha=job+lane)
                  for lane in s.LANES} for job in s.JOBS}
    groups = []
    for course in ('ordinary', 0, 1):
        copy = deepcopy(data)
        for job, group in copy.items():
            for lane in s.LANES:
                group[lane, 120] = dict(games=[rows(i) for i in range(144)], sha=f'{job}-{lane}-{course}')
        groups.append(copy)
    return groups


def terminal(a, b):
    games = 2*240*432
    devices = [dict(job=j, games=games, decisions=2000, totals=dict(seconds=elapsed),
                    resumed=elapsed is None) for j, elapsed in zip(s.JOBS, (a, b), strict=True)]
    return dict(devices=devices, games=2*games)


class Crossover(unittest.TestCase):
    def test_same_action_tapes_must_keep_controls_and_order_across_arms(self):
        base, first, second = fields()
        arms = s.combine(base, [first, second], 120)
        self.assertEqual(arms['paired']['traverse-a']['lane0', 0]['sha'], 'traverse-a-lane0-0')
        self.assertEqual(arms['paired']['traverse-b']['lane0', 0]['sha'], 'traverse-b-lane0-1')
        self.assertEqual(arms['single']['traverse-b']['lane1', 0]['sha'], 'traverse-b-lane1-0')
        games = second['traverse-b']['lane1', 120]['games']
        games.reverse()
        with self.assertRaisesRegex(ValueError, 'Unmatched opening'):
            s.combine(base, [first, second], 120)
        games.reverse()
        games[28].winners['hard', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'Unmatched opening'):
            s.combine(base, [first, second], 120)

    def test_per_device_time_never_blends_waves_or_double_counts_children(self):
        times = s.clocks([terminal(7200, 7200), terminal(7200, 3600), terminal(3600, 14400)])
        self.assertEqual(times['ordinary']['hours_per_learner'], 1.)
        self.assertEqual(times['paired']['hours_per_learner'], 1.5)
        self.assertEqual(times['single']['hours_per_learner'], .5)
        rates = {k: np.full((4, 144), v) for k, v in dict(hard_control=.2, parent=.3, ordinary=.31,
                                                         single=.32, paired=.34).items()}
        result = s.contrast(rates, np.ones((2, 144))/144, 240, times)
        key = 'paired_minus_single'
        self.assertAlmostEqual(result['changes_pp'][key]['pp'], 2.)
        self.assertAlmostEqual(result['gain_pp_per_mean_gpu_hour'][key]['pp'], 4/1.5-2/.5)
        times = s.clocks([terminal(7200, 7200), terminal(None, 3600), terminal(3600, 14400)])
        self.assertIsNone(times['paired']['hours_per_learner'])
        self.assertEqual(times['single']['hours_per_learner'], .5)
        result = s.contrast(rates, np.ones((2, 144))/144, 240, times)
        self.assertNotIn(key, result['gain_pp_per_mean_gpu_hour'])
        self.assertIn(key, result['changes_pp'])

    def test_paired_uncertainty_clusters_both_siblings_and_keeps_family_weights(self):
        delta = np.tile([0., 1.], (4, 72))
        crossed = np.eye(144)[[0, 1]]
        value = s.effect(delta, crossed)
        expected = s.circuit_growth.estimate(delta[::2].tolist(), 1)
        self.assertEqual(value['paired95'], expected['paired95_pp'])
        self.assertEqual(value['family95'], [2.5, 97.5])
        self.assertEqual(value['pp'], 50.)
        value = s.effect(delta*np.array([[1], [-1], [-1], [1]]), crossed)
        self.assertEqual(value['pp'], 0.)
        self.assertEqual(value['by_rate'], {'3e-06': 50., '6e-06': -50.})
        self.assertIsNone(value['paired95'])


if __name__ == '__main__':
    unittest.main()
