"""Check overlap bounds separately from the measured refresh cost."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lag_window import allowance, project


def fixture(lengths):
    windows = []
    runs = [dict(slot=s, startup_s=0., finish_s=0., events=[]) for s in range(2)]
    for i, (collect, verify, learn) in enumerate(lengths):
        v = collect+verify
        windows.append(dict(index=i, rollout=0., release=collect, verified=v))
        runs[i % 2]['events'].extend([None, None, dict(index=i, clock=v), dict(index=i, clock=v+learn)])
    return dict(runs=runs, handoff=dict(windows=windows))


class Window(unittest.TestCase):
    def test_first_round_uses_the_parent_and_recovery_holds_the_actor(self):
        t = fixture([(2, 6, 6)]*6)
        self.assertEqual(project(t, None), 48.)
        self.assertEqual(project(t, 0.), 44.)
        self.assertEqual(project(t, .5), 46.)
        self.assertAlmostEqual(allowance(t, 46.), .5)
        with self.assertRaisesRegex(ValueError, 'deadline'):
            allowance(t, 43.)

    def test_third_batch_must_wait_for_own_first_update(self):
        t = fixture([(1, 0, 12), (1, 0, 1), (1, 0, 1), (1, 0, 1), (1, 20, 1), (1, 0, 1)])
        # A0 saves at 13. A2 can then start and finishes verification at 34.
        # A2 and B2 each need one additional second in order.
        self.assertEqual(project(t, 0.), 36.)


if __name__ == '__main__':
    unittest.main()
