"""E1259. Check the paired worker package, commands and sparse restart evidence."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_delta
import cloud_queue as cloud
import group_clock
import grow_plan
import queue_reach
import queue_stitch as worker
import stitch_plan as plan
from stitch_rehearsal import histories


class StitchOperator(unittest.TestCase):
    def test_worker_has_both_boundary_modules_outside_the_learner_overlay(self):
        self.assertEqual((plan.EXE, plan.SIM), (queue_reach.EXE, queue_reach.SIM))
        self.assertEqual(plan.WORKERS[2], 'queue_stitch.py')
        self.assertEqual(len(plan.WORKERS), len(set(plan.WORKERS)))
        pins = worker._fixed()
        self.assertEqual(pins['native_audit.py'], plan.referee.SCRIPTS['native_audit.py'])
        for name in ('stitch_memory.py', 'stitch_gate.py'):
            self.assertIn(name, plan.WORKERS)
            self.assertNotIn(name, pins)
            self.assertNotIn(name, [Path(m.__file__).name for m in plan.MODULES])
        self.assertIs(group_clock.pilot(plan.TARGET.name), plan.adapter)

    def test_only_lower_rate_grow_inputs_can_seed_both_arms(self):
        route = circuit_delta.FORKS[plan.TARGET.name]
        launch, _, sources = circuit_delta._route(False, False, route)
        self.assertEqual(launch, grow_plan.LAUNCH)
        self.assertEqual(set(sources), set(dict(plan.paths()).values()))
        self.assertEqual(plan.SEEDS, {'stitch-a': (1823, 1823), 'stitch-b': (1831, 1831)})
        self.assertEqual(plan.TREATMENT, {'stitch-a': 1, 'stitch-b': 0})
        self.assertEqual(tuple(plan.SEEDS), tuple(job['name'] for job in plan.jobs()))
        for device, job in enumerate(plan.jobs()):
            self.assertTrue(cloud.window_job(job))
            self.assertEqual(cloud.harness_for(job), plan.WORKERS[2])
            name, args = job['name'], job['args']
            self.assertEqual(args[2:5], ['--window-curve', '40', '--scratch'])
            source, slot = plan.parents.STREAMS[name][:2]
            self.assertEqual((source, slot), ('grow-'+name[-1], device))
            self.assertEqual(sources[args[5]], f'{circuit_delta.directory(device, launch)}/.neural/'
                                               f'{source}/lane{slot}/0239.pt')
            self.assertEqual(worker.job(args), job)
            for index, bad in ((3, '240'), (5, args[5].replace('parent.pt', 'lane1.pt')), (9, 'old-actor')):
                with self.subTest(arg=index), self.assertRaises(ValueError):
                    worker.job(args[:index]+[bad]+args[index+1:])
            for arm, seed in enumerate(plan.SEEDS[name]):
                root = Path(args[1])
                for smoke, updates in ((False, 40), (True, 4)):
                    cmd = worker.command(root, arm, seed, plan.EXE, smoke)
                    self.assertEqual(Path(cmd[cmd.index('--checkpoint')+1]), root/'scratch.pt')
                    self.assertEqual(int(cmd[cmd.index('--iterations')+1]), updates)
                    self.assertEqual(float(cmd[cmd.index('--lr')+1]), 3e-6)

    def test_both_rehearsal_histories_must_match_including_late_markers(self):
        folder = Path(self.enterContext(TemporaryDirectory()))
        job = plan.jobs()[1]
        for arm, lane in enumerate(plan.LANES):
            for i in range(4):
                proof = dict(slot=arm, enabled=arm == 0, iteration=i,
                             passes=[dict(order=str(j), cuts=arm) for j in range(2)])
                for run in ('full', 'resumed'):
                    path = folder/run/job['outputs'][0]/lane/f'{i:04d}.ready.json'
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(json.dumps(dict(stitch=proof)))
        histories(folder, job)
        proof['passes'][1]['order'] = 'different'
        path.write_text(json.dumps(dict(stitch=proof)))
        with self.assertRaisesRegex(ValueError, 'after restart'):
            histories(folder, job)


if __name__ == '__main__':
    unittest.main()
