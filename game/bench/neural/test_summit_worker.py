"""E1293. Check Summit commands, parent assignments and checkpoint isolation on CPU."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_rule
import ascent_window
import queue_ascent as previous
import queue_summit as worker
import summit_parents as parents
import summit_referee
import summit_rule as rule
import summit_window as window


class SummitWorker(unittest.TestCase):
    def test_same_two_pass_training_for_every_lane_and_restart(self):
        self.assertEqual((worker.SIM, worker.EXE, worker.STAGING, worker.FROZEN),
                         (previous.SIM, previous.EXE, previous.STAGING, previous.FROZEN))
        pins = worker._fixed()
        self.assertEqual(pins['native.py'], parents.WORKER)
        self.assertEqual(worker.REFEREE, summit_referee.SCRIPTS)
        self.assertEqual(pins['native_audit.py'], summit_referee.SCRIPTS['native_audit.py'])
        self.assertFalse(any('ascent' in key for key in pins))
        _, reference, *_ = previous.harness(worker.__file__, rule, parents, worker.CROSSOVER, worker._fixed)
        for name, seeds in worker.SEEDS.items():
            old = 'ascent-'+name[-1]
            root = Path('.neural')/name
            for slot, seed in enumerate(seeds):
                before = previous.SEEDS[old][slot]
                for smoke in (False, True):
                    args = previous.command(root.with_name(old), slot, before, previous.EXE, smoke)
                    expected = [arg.replace(old, name) for arg in args]
                    expected[expected.index('--seed')+1] = str(seed)
                    command = worker.command(root, slot, seed, worker.EXE, smoke)
                    self.assertEqual(command, expected)
                    self.assertEqual(command, reference(root, slot, seed, worker.EXE, smoke))
                    self.assertEqual(command[command.index('--epochs')+1], '2')
                    self.assertEqual(float(command[command.index('--lr')+1]), worker.rate(name, slot))
                with self.assertRaises(ValueError):
                    worker.command(root, slot, before, worker.EXE, False)

    def test_reject_wrong_course_in_both_job_and_snapshot(self):
        self.assertEqual(worker.CROSSOVER.jobs, window.NAMES)
        for name in window.NAMES:
            args = ['bench/native_trial.py', '.neural/'+name, '--window-curve', '240',
                    '--scratch', '.neural/study/'+name+'/parent.pt', '--past', worker.PAST, '--exe', worker.EXE]
            job = worker.job(args)
            self.assertEqual(window._scope(job, 240), '.neural/'+name)
            with self.assertRaises(ValueError):
                ascent_window._scope(job, 240)
            other = [arg.replace('summit-', 'ascent-') for arg in args]
            with self.assertRaises(ValueError):
                worker.job(other)
            with self.assertRaises(ValueError):
                window._scope(previous.job(other), 240)

    @unittest.skipUnless(Path('.neural/cloud-ascent-e1268/origins.json').is_file(), 'Needs Ascent origins')
    def test_inherited_optimizer_and_synthetic_endpoints(self):
        path = Path('.neural/cloud-ascent-e1268/origins.json')
        origin = ascent_rule.Course(path.read_bytes(), parents.MANIFEST)
        pairs = {}
        for job in worker.SEEDS:
            pair = pairs[job] = {}
            for lane in worker.LANES:
                base = parents.lineage(origin, job, lane)
                pair[lane] = dict(base, archive=parents.digest(job.encode()),
                                  checkpoint=parents.digest((job+lane).encode()),
                                  adam_steps=base['initial_steps']+480)
        raw = parents.canonical(dict(version=1, updates=240, plan=parents.PLAN, launch=parents.LAUNCH,
                                     report='c'*64, parents=pairs))
        pin = parents.digest(raw)
        course = rule.Course(raw, pin)
        ref, *_ = ascent_rule.continuation(parents, worker.schedules, rule.TREATMENT)
        original = ref(raw, pin)
        for job, seeds in worker.SEEDS.items():
            for slot, seed in enumerate(seeds):
                lane = worker.LANES[slot]
                workload = worker.WORKLOADS[f'{job}-{slot}']
                record = course.assignment(seed, lane, workload)
                self.assertEqual(record, original.assignment(seed, lane, workload))
                self.assertEqual(record['parent'], pairs[job][lane])
                args = SimpleNamespace(output=Path('.neural')/job/lane, seed=seed, lr=record['rate'],
                                       epochs=2, entropy=record['entropy'])
                self.assertEqual(course.ppo_args(args, record), args)
                args.epochs = 1
                with self.assertRaises(ValueError):
                    course.ppo_args(args, record)
                with self.assertRaises(ValueError):
                    course.assignment(seed, lane, record['parent']['workload'])
        with self.assertRaisesRegex(ValueError, 'endpoint manifest'):
            course.admit(SimpleNamespace(device='cuda'), None, None, None)
        binding = rule.binding(raw)
        self.assertIn(b'from summit_parents import restore', binding)
        self.assertNotIn(b'from ascent_', binding)


if __name__ == '__main__':
    unittest.main()
