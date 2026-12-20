"""Keep full repair costs in throughput and out of the reused-credit residual."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_lifetime as study


def block():
    log = []
    for i in range(study.crossover.BLOCK):
        repair = i == 1
        log.extend([dict(iteration=i, teacher_free=True, games=432, decisions=900),
                    dict(verified=432, streamed=True, audit_s=1., replayed=[7] if repair else [], disputed=[]),
                    dict(total_s=20., epochs_s=[3., 3.], reused_credit=not repair,
                         credit_s=8. if repair else 3., early_credit_s=0. if repair else 2.,
                         staging_s=2., stage_requested=True, reused_stage=not repair,
                         early_stage_s=0. if repair else 1.)])
    return log


class TestLifetime(unittest.TestCase):
    def test_repair_is_not_turnover(self):
        rows = study.lane(block(), 'B', staging=True)
        out = study.timed(rows, 90.)
        self.assertEqual((out['reused'], out['staged'], out['repairs']), (8, 8, 1))
        self.assertEqual((out['credit_s'], out['residual_s'], out['mean_s']), (32., 8., 1.))
        self.assertEqual(out['games_h'], 9*432*3600/90)
        self.assertIsNone(study.summary(rows[1:2])['mean_s'])

    def test_release_seconds_exclude_first_assignment_and_repairs(self):
        rows = study.lane(block(), 'B', staging=True)
        for row in rows:
            row['release'] = dict(unpack_s=.5, unpack_cpu_s=.25, drop_s=.125, drop_cpu_s=.1)
        split = study.release_times(rows)
        self.assertEqual((split['reused'], split['residual_s'], split['unpack_s'], split['drop_s']),
                         (7, 7., 3.5, .875))
        rows[-1]['release']['drop_s'] = .6
        with self.assertRaisesRegex(ValueError, 'release timing'):
            study.release_times(rows)

    def test_unapproved_staging_and_repaired_tables_are_rejected(self):
        with self.assertRaisesRegex(ValueError, 'staging'):
            study.lane(block(), 'A', staging=False)
        log = block()
        log[5].update(reused_stage=True, early_stage_s=1.)
        with self.assertRaisesRegex(ValueError, 'staging'):
            study.lane(log, 'B', staging=True)


if __name__ == '__main__':
    unittest.main()
