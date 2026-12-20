"""Guard E786's pair against partial launch and mixed study or restart records."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import dual_queue
import balance_plan as plan
import balance_results
import bounded_replicates
import mechanics_plan
from test_balance_rule import batch
import peer_follow
import queue_balance
import retire_inputs


class BalanceLaunch(unittest.TestCase):
    def test_both_parents_required_under_the_new_launcher(self):
        jobs = plan.jobs()
        lanes = [[j['name']] for j in jobs]
        previous = mechanics_plan
        self.assertEqual(peer_follow.predecessor('balance'),
                         (previous.TARGET, previous.LAUNCH, 'mechanics.verified.json'))
        files = {j['args'][5]: plan.PARENTS[j['name']] for j in jobs}
        self.assertEqual(retire_inputs._training_inputs(plan.TARGET, plan.LAUNCH, jobs, lanes, files), files)
        with self.assertRaises(ValueError):
            retire_inputs._training_inputs(plan.TARGET, previous.LAUNCH, jobs, lanes, files)
        with TemporaryDirectory() as tmp:
            root = Path(tmp)/plan.TARGET.name
            root.mkdir()
            archive = root/'inputs.tar.gz'
            archive.write_bytes(b'test')
            package = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(archive))

            def route(request, assignment=lanes):
                (root/'lanes.json').write_text(json.dumps(assignment))
                (root/'jobs.json').write_text(json.dumps(dict(package, jobs=request)))
                return tuple(p.name for p in dual_queue.plan(root)[2][2:])

            self.assertEqual(route(jobs), plan.WORKERS)
            self.assertIn('early_duplex.py', plan.WORKERS)
            for other in [jobs[:1], jobs[::-1], previous.jobs(), [jobs[0], previous.jobs()[1]]]:
                with self.assertRaises(ValueError):
                    route(other)
            with self.assertRaises(ValueError):
                route(jobs, lanes[::-1])

    def test_common_opening_does_not_hide_changed_ppo_credit(self):
        protocol = balance_results.protocol()
        for job, slot in plan.TREATMENT.items():
            for index in (0, 1):
                enabled = index == slot
                arm = f'lane{index}'
                raw = 'a'*64
                update = dict(games=2, decisions=4, balance=plan.adapter.adjust(batch(), enabled),
                              baseline_behavior_sha256=raw, behavior_sha256='b'*64 if enabled else raw)
                timer = dict(effective_entropy=.003, shared=dict(enabled=True),
                             warm_rate=dict(shared=True, entropy=.003, balanced=enabled))
                log = [update, dict(ppo=dict(change_loss=.1)), dict(ppo=dict(change_loss=.2)), timer]
                queue_balance.verify_log(log, enabled)
                self.assertEqual(bounded_replicates.raw_behavior(protocol, update, arm, [], job=job), raw)
                with self.assertRaises(ValueError):
                    bounded_replicates.raw_behavior(protocol, update, f'lane{1-index}', [], job=job)
                update['behavior_sha256'] = raw if enabled else 'b'*64
                with self.assertRaises(ValueError):
                    queue_balance.verify_log(log, enabled)
                with self.assertRaises(ValueError):
                    bounded_replicates.raw_behavior(protocol, update, arm, [], job=job)


if __name__ == '__main__':
    unittest.main()
