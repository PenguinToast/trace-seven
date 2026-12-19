"""Gate E532 timing on verified trajectory and graph evidence."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lean_results import coverage, summarize


class LeanResults(unittest.TestCase):
    def test_rejects_extra_lease_and_control_contamination(self):
        actor = dict(frames=[8, 2, 1])
        lean = dict(leases=[[8, 2, 1]], refreshes=[1, 1])
        row = dict(timing=dict(lean_actor=lean),
                   routes=dict(ordered_actor=actor, replayed=[], disputed=[]))
        self.assertEqual(coverage(row, True), 2)
        with self.assertRaises(ValueError):
            coverage(row, False)
        lean.update(leases=[[8, 2, 0], [0, 0, 1]])
        with self.assertRaises(ValueError):
            coverage(row, True)

    def test_agreement_between_arms_alone_cannot_publish_a_ratio(self):
        def device(i):
            def times(v):
                return dict(seconds=v, native_s=v, rollout_s=v, learning_s=v, ppo_s=v)
            return dict(slot=i, start=i, end=10+i, differences=dict(within=[], control=[], lean=[]),
                        metrics=dict(lean=times(4+i), control=times(5+i)))
        rows = [device(0), device(1)]
        self.assertAlmostEqual(summarize(rows)['comparisons']['seconds']['ratio'], 11/9)
        rows[1]['differences']['lean'] = rows[1]['differences']['control'] = ['behavior']
        self.assertEqual(summarize(rows)['comparisons'], {})
        rows[1]['start'] = rows[0]['end']
        with self.assertRaises(ValueError):
            summarize(rows)
