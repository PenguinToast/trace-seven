"""E1268. Protect the lane recipe, origin, verifier and per-job archive bindings."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_parents as parents
import ascent_referee as referee
import ascent_rule as rule
import ascent_window as window
import queue_ascent as worker
import queue_reach as old
import reach_rule
import reach_window


class AscentWorker(unittest.TestCase):
    def test_frozen_learner_and_two_pass_commands_keep_lane_rates(self):
        self.assertEqual((worker.SIM, worker.STAGING, worker.FROZEN), (old.SIM, old.STAGING, old.FROZEN))
        self.assertEqual(worker._fixed()['native.py'], parents.WORKER)
        self.assertEqual(worker.CROSSOVER.jobs, window.NAMES)
        for name, seeds in worker.SEEDS.items():
            prior = 'reach-'+name[-1]
            for slot, seed in enumerate(seeds):
                previous = old.SEEDS[prior][slot]
                for smoke in (False, True):
                    before = old.command(Path('.neural')/prior, slot, previous, old.EXE, smoke)
                    expected = [arg.replace(prior, name) for arg in before]
                    expected[expected.index('--seed')+1] = str(seed)
                    self.assertEqual(worker.command(Path('.neural')/name, slot, seed, worker.EXE, smoke),
                                     expected)
                with self.assertRaises(ValueError):
                    worker.command(Path('.neural')/name, slot, previous, worker.EXE, False)
        with self.assertRaisesRegex(ValueError, 'boundary'):
            worker.harness(worker.__file__, rule, parents, old.CROSSOVER, worker._fixed)

    def test_snapshot_and_worker_reject_sibling_jobs(self):
        for name in window.NAMES:
            args = ['bench/native_trial.py', '.neural/'+name, '--window-curve', '240',
                    '--scratch', '.neural/study/'+name+'/parent.pt', '--past', worker.PAST, '--exe', worker.EXE]
            self.assertEqual(window._scope(worker.job(args), 240), '.neural/'+name)
            with self.assertRaises(ValueError):
                old.job(args)
            with self.assertRaises(ValueError):
                reach_window._scope(worker.job(args), 240)
            other = [arg.replace('ascent-', 'reach-') for arg in args]
            with self.assertRaises(ValueError):
                worker.job(other)
            with self.assertRaises(ValueError):
                window._scope(old.job(other), 240)

    @unittest.skipUnless(Path('.neural/cloud-reach-e1239/origins.json').is_file(), 'Needs Reach origins')
    def test_training_cannot_admit_synthetic_rehearsal(self):
        path = Path('.neural/cloud-reach-e1239/origins.json')
        previous = reach_rule.Course(path.read_bytes(), parents.MANIFEST)
        pairs = {}
        for job in worker.SEEDS:
            pair = pairs[job] = {}
            for slot, lane in enumerate(parents.LANES):
                base = parents.lineage(previous, job, lane)
                pair[lane] = dict(base, archive=parents.digest(job.encode()),
                                  checkpoint=parents.digest((job+lane).encode()),
                                  adam_steps=base['initial_steps']+480)
        raw = parents.canonical(dict(version=1, updates=240, plan=parents.PLAN, launch=parents.LAUNCH,
                                     report='c'*64, parents=pairs))
        course = rule.Course(raw, parents.digest(raw))
        for job, pair in pairs.items():
            for slot, lane in enumerate(parents.LANES):
                record = course.assignment(worker.SEEDS[job][slot], lane, worker.WORKLOADS[f'{job}-{slot}'])
                self.assertEqual((record['rate'], record['parent']), (pair[lane]['rate'], pair[lane]))
        with self.assertRaisesRegex(ValueError, 'endpoint manifest'):
            course.admit(SimpleNamespace(device='cuda'), None, None, None)

    @unittest.skipUnless(Path('.neural/cloud-relay-e859/inputs.tar.gz').is_file(), 'Needs E859 reference')
    def test_change_only_the_two_referee_schedules_and_recheck_both(self):
        from test_verified_referee import unpack
        with TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()/'overlay'
            original = unpack(Path('.neural/cloud-relay-e859').resolve(), folder)
            final = referee.stage(folder, original)
            self.assertEqual(worker.REFEREE, referee.SCRIPTS)
            self.assertEqual({k for k in original if original[k] != final[k]}, {referee.NATIVE})
            for key in (referee.NATIVE, referee.PRIVATE+referee.AUDIT):
                raw = referee.read(folder/key, final[key])
                self.assertIn(b'ascent-([ab])', raw)
                self.assertNotIn(b'reach-([ab])', raw)
                with self.assertRaisesRegex(ValueError, 'verifier'):
                    referee.verify(final | {key: 'b'*64})
