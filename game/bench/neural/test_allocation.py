"""Compute allocation must preserve paired experiments and avoid using win rates."""
import unittest
from pathlib import Path

from allocation import FORK, INTERVAL, LIMIT, MINIMUM, RATES, REPEATS, START, another_interval, plan
from scale import arguments


class AllocationTest(unittest.TestCase):
    def test_matched_forks_versus_independent_scratch_continuation(self):
        runs = {name: arguments(task) for name, task in plan(Path('local'), 'bun').items()}
        scratch = runs.pop('long-f')
        self.assertEqual((scratch.lane, scratch.at, scratch.total, scratch.ready_ms),
                         ('scratch', START, START + LIMIT, 0))
        self.assertEqual(len(runs), 6)
        fields = set()
        for repeat in REPEATS:
            arms = [runs[f'imitation-rate-{repeat}-{rate}'] for rate in RATES]
            self.assertEqual(tuple(a.imitation_lr_scale for a in arms), RATES)
            self.assertIsNone(arms[0].initial_panels)
            for arm in arms:
                self.assertEqual((arm.lane, arm.at, arm.total, arm.ready_ms),
                                 ('imitation', START, START+FORK, None))
                self.assertEqual((arm.from_run, arm.rival), (scratch.from_run, scratch.rival))
                if arm is not arms[0]:
                    self.assertEqual(arm.initial_panels, arms[0].directory)
                self.assertEqual((arm.control_cache, arm.deals), (arms[0].control_cache, arms[0].deals))
                fields.add(arm.deals)
        self.assertEqual(len(fields | {scratch.deals}), 3)

    def test_choose_closest_whole_interval_from_training_time_only(self):
        self.assertTrue(another_interval(INTERVAL, 40, 1))
        self.assertTrue(another_interval(MINIMUM, 40, 12))
        self.assertFalse(another_interval(MINIMUM, 40, 11))
        self.assertFalse(another_interval(LIMIT, 20, 10))
        for count, active in ((MINIMUM+1, 2), (MINIMUM, 0), (MINIMUM, float('nan'))):
            with self.assertRaises(ValueError):
                another_interval(count, active, 1)
