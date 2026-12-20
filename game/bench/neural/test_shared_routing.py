"""E721 must stay isolated from the older grouped forks on launch and readback."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import cloud_queue
import curve_results
import dual_queue
import group_plan
import ordered_curve_results
import retire_inputs
import retire_rounds
import shared_epoch
import shared_plan as plan
import shared_retry_plan as retry
import shared_results
from test_ordered_curve import marker
import tiling_plan
import window_archive


class SharedRouting(unittest.TestCase):
    def test_live_graph_guard_uses_packaged_actor(self):
        old = {retry.ACTOR: retry.BEFORE}
        group_plan.check_live_graphs(old)
        shared = old | {retry.PREFIX+'shared_epoch.py': plan.SCRIPTS['shared_epoch.py']}
        with self.assertRaisesRegex(ValueError, 'inference mode'):
            group_plan.check_live_graphs(shared)
        group_plan.check_live_graphs(shared | {retry.ACTOR: retry.AFTER})

    def test_retry_keeps_games_but_separates_archives(self):
        original = shared_results.protocol()
        spec = curve_results.study_for(retry.TARGET)
        self.assertEqual(spec, retire_rounds.window_reader(spec.root).protocol())
        self.assertEqual(spec.launch, retry.LAUNCH)
        self.assertNotEqual(spec.launch, original.launch)
        self.assertEqual((spec.seeds, spec.reference), (original.seeds, original.reference))
        jobs = plan.jobs()
        lanes = [[j['name']] for j in jobs]
        files = {j['args'][5]: plan.PARENTS[j['name']] for j in jobs}
        self.assertEqual(retire_inputs._training_inputs(retry.TARGET, spec.launch, jobs, lanes, files), files)
        with self.assertRaisesRegex(ValueError, 'Changed training input'):
            retire_inputs._training_inputs(retry.TARGET, original.launch, jobs, lanes, files)

    def test_resource_cost_excludes_time_waiting_for_the_other_learner(self):
        # The faster arm waited longer. Counting all staging time would
        # reverse the result and confuse resource cost with wall time.
        def run(slot, interval, wait):
            events = []
            for i in range(40):
                events.extend([{}, {}, dict(clock=10*i, wait_s=wait), dict(clock=10*i+interval)])
            return dict(slot=slot, events=events)
        study = dict(resumed=False, clock=dict(runs=[run(0, 4, 0), run(1, 2, 4)]))
        gates = shared_results.gate_times(study)
        detail = dict(gates=gates, training=dict(control=dict(lane='lane0'), shared=dict(lane='lane1')))
        coverage = dict(lane0=dict(ppo_s=120, staging_s=20), lane1=dict(ppo_s=60, staging_s=170))
        device = dict(resumed=False, detail=detail, coverage=coverage,
                      training={k: dict(decisions=1000) for k in coverage})
        row = shared_results.cost(device)
        self.assertEqual(row['arms']['shared']['including_stage_s'], 70)
        self.assertEqual(row['exclusive_choices_s_speedup'], 2)
        self.assertEqual(row['including_stage_choices_s_speedup'], 2)
        self.assertIsNone(shared_results.gate_times(dict(resumed=True)))
        self.assertIsNone(shared_results.cost(dict(resumed=True)))

    def test_only_the_complete_pair_uses_the_shared_worker(self):
        a, b = plan.jobs()
        with TemporaryDirectory() as tmp:
            root = Path(tmp)/'cloud-shared-e721'
            root.mkdir()
            archive = root/'inputs.tar.gz'
            archive.write_bytes(b'fixture')
            package = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(archive))

            def route(jobs, lanes=(('shared-a',), ('shared-b',))):
                (root/'lanes.json').write_text(json.dumps(lanes))
                (root/'jobs.json').write_text(json.dumps(dict(package, jobs=jobs)))
                return dual_queue.plan(root)[2]

            workers = tuple(p.name for p in route([a, b])[2:])
            self.assertEqual(workers, plan.WORKERS)
            self.assertEqual(workers, (*tiling_plan.WORKERS[:2], 'queue_shared.py', *tiling_plan.WORKERS[3:]))
            for pair in ([a], [b, a], [a, tiling_plan.jobs()[1]], tiling_plan.jobs()):
                with self.subTest(jobs=pair), self.assertRaisesRegex(ValueError, 'E721'):
                    route(pair)
            with self.assertRaisesRegex(ValueError, 'E721'):
                route([a, b], [['shared-b'], ['shared-a']])
            for index, value in ((2, '--ordered-curve'), (3, '240'), (5, a['args'][5]),
                                 (7, b['args'][5]), (9, '.neural/progress-e552')):
                args = b['args'].copy()
                args[index] = value
                with self.subTest(index=index), self.assertRaisesRegex(ValueError, 'E721'):
                    route([a, dict(b, args=args)])

    def test_snapshots_and_original_inputs_cannot_cross_studies(self):
        jobs = plan.jobs()
        for job in jobs:
            with patch.object(window_archive, 'validate', return_value={'count': 80}) as validate:
                cloud_queue.check_snapshot(Path('archive'), job, True, 80)
                validate.assert_called_once_with(Path('archive'), job, terminal=True)
            with self.assertRaisesRegex(ValueError, 'E721'):
                cloud_queue.harness_for(dict(job, name='tiling-a'))
        lanes = [[j['name']] for j in jobs]
        files = {j['args'][5]: plan.PARENTS[j['name']] for j in jobs}
        inputs = retire_inputs._training_inputs
        self.assertEqual(inputs(plan.TARGET, plan.LAUNCH, jobs, lanes, files), files)
        for key, assigned in ((tiling_plan.LAUNCH, jobs), (plan.LAUNCH, tiling_plan.jobs())):
            with self.assertRaisesRegex(ValueError, 'Changed training input'):
                inputs(plan.TARGET, key, assigned, lanes, files)

    def test_identical_seed_is_bound_to_opposite_treatment_lanes(self):
        spec = shared_results.protocol()
        self.assertEqual(curve_results.study_for(plan.TARGET), spec)
        self.assertIs(retire_rounds.window_reader(spec.root), shared_results)
        for slot, (name, seeds) in enumerate(plan.SEEDS.items()):
            for i, seed in enumerate(seeds):
                lane, workload = 'lane'+str(i), plan.WORKLOADS[f'{name}-{i}']
                record = plan.adapter.assignment(seed, lane, workload)
                self.assertIs(record['shared'], slot != i)
                timer = dict(warm_rate=record, effective_lr=3e-6, effective_entropy=.003, ppo_no_prefill=True)
                bounded_replicates.check_boost_timer(timer, lane, 39, spec, seed=seed, workload=workload)
                with self.assertRaises(ValueError):
                    bounded_replicates.check_boost_timer(timer, 'lane'+str(1-i), 39, spec,
                                                        seed=seed, workload=workload)

    def test_both_arms_use_the_shared_study_verifier_only_for_e721(self):
        files = {}
        for lane, mode in (('lane0', 'dense'), ('lane1', 'shared')):
            row = marker(mode)
            shared = dict(enabled=mode == 'shared')
            timer = row['log'][-1]
            timer.update(shared=shared, warm_rate=plan.adapter.assignment(1091, lane, plan.WORKLOADS['shared-a-0']),
                         effective_entropy=.003, effective_lr=3e-6)
            if mode == 'shared':
                for counts in timer['ordered_ppo']['passes']:
                    counts.update(board=80, actions=35)
                batch = dict(gathers=1, norm_groups=[1], steps=1, shapes=[[1, 80, 35, 0, 4, 1]])
                shared.update(device='cuda', library=shared_epoch.LIBRARIES['cuda'], blocks=1,
                              live=[80, 35, 0], passes=[batch, batch], eligible=0, dynamic=2,
                              captures=0, capture_host_s=0, readout=128, projected=230, dense=1408)
            files[lane+'/0000.ready.json'] = json.dumps(row)
        runs = {k: dict(decisions=12) for k in ('lane0', 'lane1')}
        report = ordered_curve_results.coverage(files, runs, rounds=1, shared=True)
        self.assertEqual(report['lane0']['fallback']['dense'], 1)
        self.assertEqual(report['lane1']['fallback']['shared'], 1)
        self.assertEqual(report['lane1']['board'], 160)
        with self.assertRaises(ValueError):
            ordered_curve_results.coverage(files, runs, rounds=1)
        a = json.loads(files['lane0/0000.ready.json'])
        a['log'][-1]['shared']['enabled'] = True
        with self.assertRaisesRegex(ValueError, 'wrong assignment'):
            ordered_curve_results.coverage(files | {'lane0/0000.ready.json': json.dumps(a)},
                                           runs, rounds=1, shared=True)
        b = json.loads(files['lane1/0000.ready.json'])
        b['log'][-1]['shared'].update(device='cpu', library=shared_epoch.LIBRARIES['cpu'])
        files['lane1/0000.ready.json'] = json.dumps(b)
        with self.assertRaisesRegex(ValueError, 'CPU rehearsal'):
            ordered_curve_results.coverage(files, runs, rounds=1, shared=True)


if __name__ == '__main__':
    unittest.main()
