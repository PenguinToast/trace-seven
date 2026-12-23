"""Check real assignment boundaries before accepting and resuming line-credit training."""
from contextlib import chdir
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import dual_queue
import line_gate
import line_plan as plan
from test_credit_route import package
from test_queue_line import smoke_marker
import voyage_window


class LineGate(unittest.TestCase):
    def test_baseline_rollout_and_all_four_optimizers(self):
        for device, job in enumerate(plan.SEEDS):
            for slot, lane in enumerate(plan.adapter.LANES):
                row = smoke_marker(device, slot, 0)
                proof, log = row['line'], row['log']
                choices, rollout, behavior = line_gate.INITIAL[proof['learner']]
                for part in (proof, log[-4]):
                    part.update(games=432, rollout_sha256=rollout, behavior_sha256=behavior)
                log[-4]['decisions'] = choices
                for epoch in log[-3:-1]:
                    epoch['ppo']['choices'] = choices
                log[-1]['shared']['device'] = 'cuda'
                line_gate.verify(row, job, lane, 0)
                for change in (dict(learner=0), dict(roots=433), dict(later=2), dict(following=0),
                               dict(changed=11), dict(terminals=3), dict(arm='opening'), dict(update=True),
                               dict(applied_sha256='e'*64), dict(passes=['c'*64]), dict(extra=0)):
                    with self.subTest(change=change), self.assertRaises(ValueError):
                        line_gate.verify(row | dict(line=proof | change), job, lane, 0)
                stale = deepcopy(row)
                stale['line']['behavior_sha256'] = stale['log'][-4]['behavior_sha256'] = 'f'*64
                with self.assertRaisesRegex(ValueError, 'initial Voyage'):
                    line_gate.verify(stale, job, lane, 0)
                stale['line']['update'] = stale['log'][-4]['iteration'] = 1
                line_gate.verify(stale, job, lane, 1)

    def test_treatment_and_voyage_dispatch_are_disjoint_with_the_same_schedules(self):
        with TemporaryDirectory() as folder, chdir(folder):
            Path('bun').write_bytes(b'\x7fELFruntime')
            root = plan.TARGET.absolute()
            package(root, plan.jobs())
            _, _, payload = dual_queue.plan(root)
            self.assertEqual(tuple(x.name for x in payload[2:]), plan.WORKERS)
            for job, old in zip(plan.jobs(), plan.original.jobs(), strict=True):
                self.assertEqual(cloud_queue.window_harness(job), 'queue_line.py')
                self.assertEqual(cloud_queue.window_harness(old), 'queue_voyage.py')
                self.assertIs(cloud_queue.window_validator(job), voyage_window)
                self.assertEqual(job['args'][:-1], old['args'][:-1])
            misplaced = plan.original.TARGET.absolute()
            package(misplaced, plan.jobs())
            with self.assertRaisesRegex(ValueError, 'fixed sustained pair'):
                dual_queue.plan(misplaced)


if __name__ == '__main__':
    unittest.main()
