"""Protect phase assignment and aggregation in the E991 scheduler study."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_scheduler as analysis
from credit_schedstat import difference


def row(index=48, phase=0):
    return [index, phase, 1_000_000,
            [1, 500_000, 100_000, 17], [0]*4, [12, 6_000_000, 300_000, 220], [0]*4]


def record():
    # Sibling crosses to a different assignment one learner update ahead.
    return dict(start=0., end=5., cpu=.1, source='pin', launch=analysis.LAUNCH,
                rows=[[row(46), row(49, 1), row(48), None] for _ in range(5)])


class Scheduler(unittest.TestCase):
    def test_stable_threads(self):
        main = (0, 20, 7, 3)
        new = (2, 21, 9, 20)
        old = (2, 21, 8, 20)
        first = (0, (48, 0), {main: [100, 100, 7], old: [1, 1, 1]})
        final = {main: [300100, 200100, 17], new: [2001, 1001, 5]}
        other = (10**9, (48, 0), final)
        self.assertEqual(difference(first, other), [48, 0, 10**6, [1, 300, 200, 10], *[[0]*4]*3])
        for change in (None, (48, 1), (50, 0)):
            self.assertIsNone(difference(first, (10**9, change, final)))
        self.assertIsNone(difference((0, (48, 3), {}), (10**9, (48, 3), {})))
        final[main][2] = 6
        with self.assertRaises(ValueError):
            difference(first, other)

    def test_crossover_and_partial_referees(self):
        from completed_gate import overlap
        for i in range(16, 240):
            for device in (0, 1):
                self.assertEqual(analysis.assigned(device, i) == 'overlap', overlap(device, i))
        data = record()
        data['rows'][0][0][5][0] = 11
        groups = analysis.report([data], 'pin')['groups']
        self.assertEqual(groups['rollout/ordinary/1']['referee']['n'], 5)
        peer = groups['peer/collected/overlap']
        self.assertEqual(peer['referee']['n'], 4)
        self.assertEqual(peer['referee']['cores'], 6.)
        self.assertEqual(peer['main']['ready_pct'], 10.)
        self.assertAlmostEqual(peer['main']['runnable_delay_pct'], 100/6)

    def test_mismatched_or_repeated_window(self):
        data = record()
        bad = deepcopy(data)
        bad['rows'][2][0][0] = 44
        for items, pin in (([data, data], 'pin'), ([data], 'other'), ([bad], 'pin')):
            with self.assertRaises(ValueError):
                analysis.report(items, pin)


if __name__ == '__main__':
    unittest.main()
