"""Guard the non-overlapping E784 and E792 assignments."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hedge_replica as replica
import terminal_trial as initial


class Replication(unittest.TestCase):
    def test_replication_cannot_reuse_selection_or_change_control_dispatch(self):
        schedule = replica.training.schedule
        first = schedule(initial.candidate(True)[1])
        second = schedule(replica.CONFIG)
        self.assertEqual(second, schedule(replica.ORDINARY))
        for name in ('fingerprints', 'pins', 'seeds'):
            self.assertTrue(set(getattr(first, name).values()).isdisjoint(getattr(second, name).values()))
        for wrong in [dict(two_step=True), dict(dispatch=False), dict(bounded_hedge=1), dict(play_prior='common')]:
            with self.assertRaises(ValueError):
                schedule(dict(replica.CONFIG, **wrong))

    def test_reject_foreign_arm_even_if_unchanged_teacher_free(self):
        for pair in (initial.OPENINGS['a'], replica.OPENINGS['b'], replica.OPENINGS['a']):
            row = dict(games=432, teacher_free=True, iteration=0,
                       rollout_sha256=pair[0], behavior_sha256=pair[1])
            if pair == replica.OPENINGS['a']:
                replica.verify(row, 'a')
            else:
                with self.assertRaises(ValueError):
                    replica.verify(row, 'a')


if __name__ == '__main__':
    unittest.main()
