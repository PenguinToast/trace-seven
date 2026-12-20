"""Attribute each activity sample once under overlapping training clocks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_activity import PHASES, phases, summarize


class TestAttribution(unittest.TestCase):
    def test_resume_edge_shift_and_overlapping_work(self):
        def lane(slot, times):
            events = [dict(event=name, clock=t, index=2+slot) for name, t in zip(PHASES, times)]
            return phases(events, [dict(save_s=1, epochs_s=[1, 1])], slot, 1, 14)

        a = lane(0, [1, 4, 5, 9])
        b = lane(1, [4, 8, 9, 13])
        self.assertEqual([a(t) for t in [0, 1, 4, 5, 6, 8, 9]],
                         ['', 'rollout', 'tail', 'stage', 'ppo', 'save', ''])
        samples = [(4.2, 20), (5.1, 40), (6.7, 100)]
        result = summarize(samples, [a, b], 0)
        self.assertAlmostEqual(result['rollout+tail']['gap_fraction'], 80/140)
        self.assertEqual(result['ppo+rollout']['gap_fraction'], 0)
        self.assertEqual(summarize(samples, [a, b], .25)['rollout']['samples'], 1)
        with self.assertRaisesRegex(ValueError, 'Concurrent'):
            summarize(samples, [b, b], 0)
        with self.assertRaisesRegex(ValueError, 'clocks'):
            lane(1, [4, 8, 11, 13])


if __name__ == '__main__':
    unittest.main()
