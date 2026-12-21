import unittest

import numpy as np

from turn_switch import ARMS, Game, jobs, later, offsets, SHARDS, WIDTH, validate
from turn_switch_score import effects


def observation(turn, step, *, main=True, count=2):
    return dict(turn=turn, steps=step, count=count, main=main, row='x', kind='decision',
                side='runner', branch='live', world=-1)


class SwitchTest(unittest.TestCase):
    def test_first_voluntary_choice_only(self):
        g = Game(dict(arm='opening'), None)
        inputs = [observation(3, 1, main=False), observation(3, 4, count=1), observation(3, 7),
                  observation(3, 12, main=False), observation(3, 18), observation(4, 23, main=False),
                  observation(5, 31), observation(5, 32)]
        choices = [g.act(f, (0, int(f['count'] > 1)), 0.) for f in inputs]
        self.assertEqual(choices, [0, 0, 1, 0, 0, 0, 1, 0])
        self.assertEqual(g.tally['first'], 2)
        self.assertEqual(g.tally['later'], 2)
        with self.assertRaises(ValueError):
            g.act(observation(4, 33), (0, 1), .25)

    def test_every_complement_and_no_skipped_round_renumbering(self):
        for t in (0, 1, 3, 4):
            for first in (True, False):
                x = [later(k, first, t) for k in ARMS]
                self.assertEqual(x, [False, True, first, not first, bool(t % 2), not t % 2])

    def test_shard_and_no_intervention_games(self):
        self.assertEqual(sorted(i+j for k in range(SHARDS) for i in offsets(k)
                                for j in range(WIDTH)), list(range(144)))
        cfg = jobs('seed', 0, 1)
        rows = [dict(**j, winner='runner', steps=3, trace='00'*32, tally={}) for j in cfg['jobs']]
        self.assertEqual(validate(rows, cfg), 0)
        rows[0]['winner'] = 'corp'
        with self.assertRaises(ValueError):
            validate(rows, cfg)
        with self.assertRaises(ValueError):
            validate(rows[1:], cfg)

    def test_attribution_and_joint_effect(self):
        # First two deals only need the opening or only the rest. Third
        # needs both. Fourth penalizes switching the policy between rounds.
        x = effects(np.array([[0,1,1,0,1,0], [0,1,0,1,1,0], [0,1,0,0,1,0], [1,1,1,1,0,0]]))
        np.testing.assert_equal(x['opening'], [1,0,.5,0])
        np.testing.assert_equal(x['within'], [0,0,.5,0])
        np.testing.assert_equal(x['between'], [0,0,0,1])
        np.testing.assert_equal(x['opening'] + x['rest'], x['growth'])
