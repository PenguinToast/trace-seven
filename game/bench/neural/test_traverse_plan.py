"""E1343. Verify the continuation takes only Summit lanes and fresh registrations."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_plan
import traverse_plan as plan


class TraversePlan(unittest.TestCase):
    def test_inherit_summit_not_short_course_optimizers(self):
        self.assertIs(plan.predecessor, summit_plan)
        self.assertEqual((plan.parents.PLAN, plan.parents.LAUNCH, plan.parents.MANIFEST),
                         (summit_plan.PLAN, summit_plan.LAUNCH, summit_plan.parents.PARENTS))
        self.assertEqual((plan.BINARY, plan.SIM, plan.REFERENCE),
                         (summit_plan.BINARY, summit_plan.SIM, summit_plan.REFERENCE))
        self.assertEqual([job['name'] for job in plan.jobs()], ['traverse-a', 'traverse-b'])
        self.assertEqual([(job, lane) for job, lane, _ in plan.paths()],
                         [(job, lane) for job in plan.parents.ORIGINS for lane in plan.parents.LANES])
        self.assertEqual(plan.worker.REFEREE, plan.referee.SCRIPTS)

    def test_every_reserved_slice_and_chance_stream_stays_reserved(self):
        plan.check_registration()
        for course in (plan.sequence, plan.unroll, plan.predecessor.registration, plan.cadence):
            with self.subTest(course=course.__name__):
                with patch.object(course, 'START', course.START+1), self.assertRaisesRegex(ValueError, 'order'):
                    plan.check_registration()
                with patch.dict(course.SEEDS, old=plan.SEEDS['traverse-a']), \
                        self.assertRaisesRegex(ValueError, 'streams'):
                    plan.check_registration()
                with patch.dict(course.WORKLOADS, old=plan.WORKLOADS['traverse-b-1']), \
                        self.assertRaisesRegex(ValueError, 'streams'):
                    plan.check_registration()

    def test_no_publication_until_both_parent_and_preview_checks_pass(self):
        attempt = summit_plan.TARGET/plan.parents.ATTEMPT
        with patch.object(plan.api, 'build') as build, patch.object(plan, 'LAUNCH', ''):
            with patch.object(plan.parents, 'REPORT', ''), self.assertRaisesRegex(ValueError, 'terminal'):
                plan.build(attempt, preview=True)
            pin = plan.digest(b'fixture')
            with patch.object(plan.parents, 'REPORT', pin), patch.object(plan.parents, 'PARENTS', pin), \
                    patch.object(plan.adapter, 'PARENTS', pin):
                with self.assertRaisesRegex(ValueError, 'reviewed Traverse preview'):
                    plan.build(attempt)
                build.assert_not_called()
                plan.build(attempt, deals=True, preview=True)
                build.assert_called_once_with(attempt, False, True, preview=True)


if __name__ == '__main__':
    unittest.main()
