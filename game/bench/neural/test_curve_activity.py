"""Use exact boundary samples so overlapping children never double charge time."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve_activity import measure


class ActivityTest(unittest.TestCase):
    def test_adjacent_gates_and_abutting_panels(self):
        def run(*events):
            return dict(events=[dict(clock=t) for t in events])

        clock = dict(start=0, end=15, runs=[run(1, 3, 4, 9), run(4, 7, 9, 14)])
        study = dict(clock=clock, panels=[dict(start=15, end=18), dict(start=19, end=21)])
        totals = dict(seconds=15, through_panels_s=21, overlap_s=3, outside_s=3,
                      rollout_s=5, learning_s=10)
        samples = [(i, dict(util_pct=i, power_w=None)) for i in range(-1, 22)]
        result = measure(study, samples, totals)
        self.assertEqual(result['through_panels']['samples'], 21)
        self.assertEqual(result['training']['samples'], 15)
        self.assertEqual(result['both']['active_pct'], 5)
        self.assertEqual(result['both']['interior_samples'], 2)
        self.assertEqual(result['learner']['samples'], 7)
        self.assertEqual(result['collector']['samples'], 2)
        self.assertEqual(result['panel']['samples'], 5)
        self.assertEqual(result['gap']['active_pct'], 18)
        with self.assertRaisesRegex(ValueError, 'phase totals'):
            measure(study, samples, dict(totals, overlap_s=0))
