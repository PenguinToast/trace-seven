"""E1351. Prevent publishing an unmatched credit comparison or an unreviewed package."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import outlook_plan as plan


class OutlookPlan(unittest.TestCase):
    def test_paired_treatment_and_new_chance_streams(self):
        plan.check_pairing()
        self.assertEqual(plan.TARGET, Path('.neural/cloud-outlook-e1351'))
        self.assertEqual([job['name'] for job in plan.jobs()], list(plan.SEEDS))
        self.assertEqual(set(dict(plan.paths())), set(plan.SEEDS))
        for data, patch_values in ((plan.TREATMENT, {'outlook-b': 1}),
                                   (plan.SEEDS, {'outlook-a': (2053, 2063)}),
                                   (plan.previous.WORKLOADS, {'old': plan.WORKLOADS['outlook-b-1']})):
            with patch.dict(data, patch_values), self.assertRaisesRegex(ValueError, 'Outlook pair'):
                plan.check_pairing()
        with patch.object(plan.previous, 'ROUNDS', 239), self.assertRaisesRegex(ValueError, 'reserved rounds'):
            plan.check_pairing()

    def test_require_independent_parent_and_preview_pins(self):
        attempt = Path('.neural/cloud-summit-e1293')/plan.handoff.ATTEMPT
        pin = plan.digest(b'test fixture')
        with patch.object(plan, '_build') as build, patch.multiple(plan, PLAN='', LAUNCH=''), \
                patch.multiple(plan.handoff, REPORT=pin, PARENTS=pin), patch.object(plan.parents, 'PARENTS', pin):
            for module, field in ((plan.handoff, 'REPORT'), (plan.handoff, 'PARENTS'),
                                  (plan.parents, 'PARENTS')):
                with patch.object(module, field, ''), self.assertRaisesRegex(ValueError, 'Summit parents'):
                    plan.build(attempt, preview=True)
            with self.assertRaisesRegex(ValueError, 'Outlook preview'):
                plan.build(attempt)
            build.assert_not_called()
            plan.build(attempt, deals=True, preview=True)
            build.assert_called_once_with(attempt, False, True, preview=True)


if __name__ == '__main__':
    unittest.main()
