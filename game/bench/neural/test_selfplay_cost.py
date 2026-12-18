"""A rerun or second gradient pass must never count as another game."""
import unittest
from selfplay_cost import check_epochs, cost


class CostTests(unittest.TestCase):
    def setUp(self):
        self.stats = dict(wall_s=100., iterations_s=90., games=1000, decisions=20000,
                          replayed=11, disputed=3)
        self.log = [dict(iteration=0, games=1000, decisions=20000),
                    dict(ppo=dict(choices=20000)), dict(ppo=dict(choices=20000)),
                    dict(total_s=90., rollout_s=40., credit_s=4., staging_s=3.,
                         epochs_s=[20., 22.], save_s=1.)]

    def test_once_per_verified_game_including_startup_and_saves(self):
        result = cost(self.stats, *check_epochs(self.log, 2), 2)
        self.assertEqual(result['games_per_hour'], 36000)
        self.assertEqual(result['decisions_per_second'], 200)
        self.assertEqual(result['seconds']['outside_iterations_s'], 10.)
        self.assertAlmostEqual(result['hours_per_million'], 1e6 / 36000)
        self.assertAlmostEqual(result['if_halved_hours_per_million']['epochs_s'], 79 / 3.6)
        self.log[-1] = dict(total_s=90.)
        self.assertNotIn('seconds', cost(self.stats, *check_epochs(self.log, 2), 2))

    def test_no_replay_only_runs_or_missing_updates(self):
        for records in (self.log[:-1], self.log[1:], self.log[0:1]+self.log[2:],
                        self.log+[self.log[0]], self.log[:1]+[dict(ppo=dict(choices=1))]+self.log[2:]):
            self.assertRaises(ValueError, check_epochs, records, 2)
        updates, timings = check_epochs(self.log, 2)
        for changed in (dict(rollout_s=41.), dict(epochs_s=[42.]), dict(epochs_s=[float('nan'), 22.])):
            self.assertRaises(ValueError, cost, self.stats, updates, [dict(timings[0], **changed)], 2)
        for changed in (dict(wall_s=80), dict(decisions=40000), dict(games=1011)):
            self.assertRaises(ValueError, cost, dict(self.stats, **changed), updates, timings, 2)
