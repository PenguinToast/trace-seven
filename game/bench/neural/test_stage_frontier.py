"""E973. Replay concurrent collectors and savings without dropping dependencies."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cloud_ceiling import Step, elapsed
from stage_frontier import Cost, profile, saves, time_in


class Frontier(unittest.TestCase):
    def test_refill_and_gate_both_constrain_overlap(self):
        step = Step(ready=0., collector=2., tail=1., verify=2., prepare=1., learner=5.)
        r = Cost(step, 2., 3., .4, .3, False)
        values = saves([r]*4)
        self.assertEqual(values, [11., 16., 22., 27.])
        self.assertEqual(values[-1], elapsed([step]*4, [0., 0.]))
        self.assertEqual(saves([r]*4, stage=1.), [9., 12., 18., 21.])
        self.assertEqual(saves([r]*4, stage=1., upper=True), [8., 10., 16., 18.])
        self.assertEqual(saves([r]*4, phase='learner', cut=1.), [6., 8., 12., 14.])

    def test_repair_never_reuses_provisional_stage(self):
        s = Step(0., 2., 1., 2., 1., 5.)
        r = Cost(s, 2., 3., .4, .3, True)
        self.assertEqual(saves([r, r], submit=.25, stage=1.), [11.25, 16.25])
        self.assertAlmostEqual(saves([r], phase='read', cut=.5)[0], 10.4)
        with self.assertRaises(ValueError):
            saves([replace(r, high=10., repair=False)], stage=1., upper=True)

    def test_sweep_frontier_counts_the_second_half_and_trims_one_round_per_end(self):
        step = Step(0., 20., 1., 1., 1., 5.)
        rows = [Cost(step, 1., 1., .3, .4, i in (62, 64)) for i in range(480)]
        blocks = [dict(start=i, seconds=640., interior_s=560.) for i in range(16, 240, 32)]
        result = profile(rows, blocks, rounds=16)
        self.assertEqual(result['games'], [96768, 84672])
        self.assertEqual(result['repairs'], 1)
        self.assertEqual(result['replay_s'], [7*640, 7*560])
        self.assertEqual(result['games_h']['measured'], [77760., 77760.])

    def test_trim_and_target_keep_every_selected_window(self):
        s = Step(0., 20., 1., 1., 1., 5.)
        r = Cost(s, 1., 1., .3, .4, False)
        blocks = [dict(start=i, seconds=320., interior_s=240.) for i in range(16, 240, 16)]
        clock = saves([r]*480)
        self.assertEqual(time_in(clock, blocks, True), 14*240)
        measured = profile([r]*480, blocks)
        self.assertEqual(measured['games_h']['measured'], [77760., 77760.])
        self.assertEqual(measured['games_h']['free_learner'], [77760., 77760.])
        self.assertEqual(measured['needed_cut_pct']['now']['all'], 23)
        with self.assertRaisesRegex(ValueError, 'reproduce'):
            profile([r]*480, blocks[:-1]+[dict(blocks[-1], seconds=100.)])


if __name__ == '__main__':
    unittest.main()
