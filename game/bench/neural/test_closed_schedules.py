"""Exact scope of the deal-file cleanup on a finished two-device course."""
import unittest

import closed_schedules as study
import sweep_plan as plan


class Schedules(unittest.TestCase):
    def setUp(self):
        self.rows = [
            dict(job=s['name'], slot=i, games=207360, training={f'lane{j}': dict(updates=240) for j in (0, 1)},
                 endpoints={f'lane{j}': str(i*2+j)*64 for j in (0, 1)})
            for i, s in enumerate(plan.jobs())]

    def test_only_reproducible_deals_and_both_trained_endpoints_protected(self):
        names, (batch,) = study.inventory(plan, plan.TARGET.name, self.rows)
        self.assertEqual(names, [['sweep-a'], ['sweep-b']])
        files, keep, sizes = batch
        self.assertEqual(sum(sizes.values()), 397735036)
        for i, (job,) in enumerate(names):
            self.assertEqual(files[str(i)], {f'.neural/{job}/lane{j}-workload.json': plan.WORKLOADS[f'{job}-{j}']
                                             for j in (0, 1)})
            self.assertEqual(keep[str(i)], {f'.neural/{job}/lane{j}/0239.pt': str(i*2+j)*64 for j in (0, 1)})

    def test_reject_incomplete_swapped_or_active_workers(self):
        with self.assertRaises(RuntimeError):
            study.inventory(plan, 'cloud-stitch-e1259', self.rows)
        with self.assertRaises(RuntimeError):
            study.inventory(plan, plan.TARGET.name, self.rows[::-1])
        self.rows[1]['training']['lane0']['updates'] = 239
        with self.assertRaises(RuntimeError):
            study.inventory(plan, plan.TARGET.name, self.rows)


if __name__ == '__main__':
    unittest.main()
