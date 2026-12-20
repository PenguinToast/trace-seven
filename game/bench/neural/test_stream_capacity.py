"""Scheduling constraints for the offline projection of three independent policies."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from stream_capacity import GAMES, Lane, schedule, sweep


def lane(name, *updates):
    return Lane(name, 0., updates, 0.)


class Capacity(unittest.TestCase):
    def test_actor_slot_is_reserved_through_possible_repair(self):
        # A's full batch ends at 1, its last verification ends at 7.
        # B can start at 1 but C cannot take A's slot until 7.
        # PPO for A, B and C ends at 9, 11 and 15, respectively.
        result = schedule([lane('a', (1, 2, 4, 2)), lane('b', (1, 0, 0, 2)),
                           lane('c', (1, 0, 6, 1))])
        self.assertEqual(result, dict(seconds=15., collector_idle_s=12., learner_idle_s=10.))

    def test_each_stream_requires_its_own_saved_policy_before_its_next_rollout(self):
        quick = (1, 0, 0, 1)
        # A waits for its own save at 10, then verifies until 15. B's
        # second round finishes verification at 12 but must learn last.
        self.assertEqual(schedule([lane('a', (1, 0, 0, 9), (1, 0, 4, 1)),
                                   lane('b', quick, quick)])['seconds'], 17.)

    def test_startup_exit_and_contention_are_charged_once(self):
        pair = [Lane('a', 5., ((2, 1, 1, 1),), 8.), Lane('b', 2., ((1, 0, 0, 2),), 2.)]
        self.assertEqual(schedule(pair)['seconds'], 18.)
        self.assertAlmostEqual(schedule(pair, stretch=1.05)['seconds'], 18.25)
        self.assertAlmostEqual(schedule(pair, handoff=.25)['seconds'], 18.25)

    def test_each_order_prices_all_games_and_every_group_drain(self):
        lanes = [lane(i, (1, 0, 0, 1)) for i in range(6)]
        for size, seconds in ((2, 9), (3, 8)):
            result = sweep(lanes, size)
            self.assertEqual(result['orders'], 720)
            self.assertEqual(result['games'], 6*GAMES)
            self.assertEqual(result['median_clocks']['seconds'], seconds)
            self.assertEqual(result['games_h']['median'], 3600*6*GAMES/seconds)
        for last in (lanes[0], lane(5, (1, 0, 0, 1), (1, 0, 0, 1))):
            with self.assertRaises(ValueError):
                sweep(lanes[:-1]+[last], 3)


if __name__ == '__main__':
    unittest.main()
