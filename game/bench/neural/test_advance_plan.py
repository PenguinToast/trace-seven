"""E1442. Verify the continuation takes only Traverse lanes and fresh registrations."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import traverse_plan
import advance_plan as plan


class AdvancePlan(unittest.TestCase):
    def test_inherit_traverse_not_short_course_optimizers(self):
        self.assertIs(plan.predecessor, traverse_plan)
        self.assertEqual((plan.parents.PLAN, plan.parents.LAUNCH, plan.parents.MANIFEST),
                         (traverse_plan.PLAN, traverse_plan.LAUNCH, traverse_plan.parents.PARENTS))
        self.assertEqual(plan.REFERENCE, traverse_plan.REFERENCE)
        self.assertEqual(plan.BINARY, Path('.neural/linux-e1390/trace7-sim'))
        self.assertEqual(plan.SIM, '564180e43382d8bd84a043d7d62341254457536536241e9241d10613e9a309f2')
        self.assertNotEqual(plan.EXE, traverse_plan.EXE)
        self.assertEqual([job['name'] for job in plan.jobs()], ['advance-a', 'advance-b'])
        self.assertEqual([(job, lane) for job, lane, _ in plan.paths()],
                         [(job, lane) for job in plan.parents.ORIGINS for lane in plan.parents.LANES])
        self.assertEqual(plan.worker.REFEREE, plan.referee.SCRIPTS)

    def test_every_reserved_slice_and_chance_stream_stays_reserved(self):
        plan.check_registration()
        for course in (plan.sequence, plan.unroll, plan.summit, plan.cadence, plan.predecessor.registration, plan.outlook):
            with self.subTest(course=course.__name__):
                with patch.object(course, 'START', course.START+1), self.assertRaisesRegex(ValueError, 'order'):
                    plan.check_registration()
                with patch.dict(course.SEEDS, old=plan.SEEDS['advance-a']), \
                        self.assertRaisesRegex(ValueError, 'streams'):
                    plan.check_registration()
                with patch.dict(course.WORKLOADS, old=plan.WORKLOADS['advance-b-1']), \
                        self.assertRaisesRegex(ValueError, 'streams'):
                    plan.check_registration()

    def test_no_publication_until_both_parent_and_preview_checks_pass(self):
        attempt = traverse_plan.TARGET/plan.parents.ATTEMPT
        with patch.object(plan.api, 'build') as build, patch.object(plan, 'LAUNCH', ''):
            with patch.object(plan.parents, 'REPORT', ''), self.assertRaisesRegex(ValueError, 'terminal'):
                plan.build(attempt, preview=True)
            pin = plan.digest(b'fixture')
            with patch.object(plan.parents, 'REPORT', pin), patch.object(plan.parents, 'PARENTS', pin), \
                    patch.object(plan.adapter, 'PARENTS', pin):
                with self.assertRaisesRegex(ValueError, 'reviewed Advance preview'):
                    plan.build(attempt)
                build.assert_not_called()
                plan.build(attempt, deals=True, preview=True)
                build.assert_called_once_with(attempt, False, True, preview=True)


if __name__ == '__main__':
    unittest.main()
