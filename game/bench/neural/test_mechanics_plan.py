"""Guard E770's pair against partial launch and mixed study or restart records."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import dual_queue
import mechanics_plan as plan
import peer_follow
import queue_mechanics
import retire_inputs


class MechanicsLaunch(unittest.TestCase):
    def test_both_parents_required_under_the_new_launcher(self):
        jobs = plan.jobs()
        lanes = [[j['name']] for j in jobs]
        previous = plan.original
        self.assertEqual(peer_follow.predecessor('mechanics'),
                         (previous.TARGET, previous.LAUNCH, 'shared.verified.json'))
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
            self.assertNotIn('early_duplex.py', previous.WORKERS)
            for other in [jobs[:1], jobs[::-1], previous.jobs(), [jobs[0], previous.jobs()[1]]]:
                with self.assertRaises(ValueError):
                    route(other)
            with self.assertRaises(ValueError):
                route(jobs, lanes[::-1])

    def test_both_passes_must_apply_the_actual_weight_after_resume(self):
        for weight in (.2, 0.):
            row = dict(effective_entropy=.003, effective_mechanics=weight, shared=dict(enabled=True),
                       warm_rate=dict(shared=True, entropy=.003, mechanics=weight))
            epochs = [dict(ppo=dict(change_loss=.015, mechanics_weight=weight)) for _ in range(2)]
            queue_mechanics.verify_log([*epochs, row], weight)
            for epoch in epochs:
                epoch['ppo']['mechanics_weight'] = .2 - weight
                with self.assertRaises(ValueError):
                    queue_mechanics.verify_log([*epochs, row], weight)
                epoch['ppo']['mechanics_weight'] = weight
            with self.assertRaises(ValueError):
                queue_mechanics.verify_log([*epochs, row], .2-weight)


if __name__ == '__main__':
    unittest.main()
