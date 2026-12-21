"""E953. Synthetic CUDA-shaped receipts only. No checkpoint loads or live jobs."""
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forecast_progress as reader
from forecast_progress import bounded, digest, plan, worker
from test_queue_forecast import commit


class OpeningTest(unittest.TestCase):
    def fixture(self, slot, *, tempo=False):
        if tempo:
            import tempo_results as study
            from test_tempo_results import receipt as make
            from tempo_rule import Course
            from tempo_parents import WORKER
        else:
            import forecast_results as study
            from forecast_rule import Course
            make = commit
            WORKER = study.worker.OVERLAY['native.py']
        plan = study.plan
        job = plan.jobs()[slot]
        name, seed = job['name'], plan.SEEDS[job['name']][0]
        scripts = {'native.py': WORKER, 'native_trial.py': 'e'*64}
        raw = name.encode()
        workloads = {f'{name}-{k}': digest(raw) for k in (0, 1)}
        self.enterContext(patch.dict(plan.WORKLOADS, workloads))
        self.enterContext(patch.multiple(plan, PLAN='1'*64, LAUNCH='2'*64))
        schedule = dict(seed=name+'-0/0/0', games=432, parallel=384, pairs=[[1, 2]]*432)
        self.enterContext(patch.object(reader.base, 'schedule', return_value=[schedule]))
        initial = digest(b'parent')
        course = SimpleNamespace(previous=set(), parents={name: dict(checkpoint=initial, adam_steps=400000)})
        if tempo:
            course.parents[name].update(rate=3e-6, worker=WORKER)
        course.assignment = partial(Course.assignment, course)
        spec = replace(study.protocol(), course=course)
        queue = dict(args=job['args'][1:], simulator=plan.SIM, worker=scripts['native.py'],
                     trial=scripts['native_trial.py'], past=plan.PAST_SHA, parent=initial, torch='test')
        experiment = dict(parent=initial, initial=initial, workloads=workloads, seeds=[seed, seed],
                          profile='v9-pass', teacher_free=True, simultaneous=True)
        files = {'queue.json': json.dumps(queue).encode(), 'experiment.json': json.dumps(experiment).encode()}
        manifest = dict(initial=initial, count=2, markers={})
        choices = [[0]*(2+(i < 166)) for i in range(432)]  # 1,030 policy rows
        checked = [dict(deal=i, steps=len(trace), winner='corp', passes=0, digest='d'*64)
                   for i, trace in enumerate(choices)]
        for k, lane in enumerate(plan.LANES):
            key, workload = lane+'/0000', lane+'-workload.json'
            files[workload] = raw
            hashes = {'experiment.json': digest(files['experiment.json']), 'scratch.pt': initial,
                      workload: digest(raw)}
            identity, settings = bounded.worker(queue, hashes, lane, seed, protocol=spec, workload=workload)
            files[lane+'/args.json'] = json.dumps(settings).encode()
            row = make(name, lane, 0, course.assignment(seed, lane, digest(raw)))
            row.update(identity=identity, cpu=[0], cuda=[1], shuffle=dict(
                bit_generator='PCG64', state=dict(state=7, inc=5), has_uint32=0, uinteger=0))
            audit = dict(replayed=[], disputed=[], streamed=True, native_s=.2+k, recovery_s=0., audit_s=.1)
            row['log'][0] = dict(audit, verified=432)
            row['log'][1].update(rollout_sha256='a'*64, behavior_sha256='b'*64, corp_wins=432, forced_passes=0)
            row['log'].insert(1, dict(graphs=3))  # Device log has an extra row before the update.
            if not tempo:
                row['log'][-2]['ppo']['forecast']['squared_error'] += k
            files[key+'.json'] = json.dumps(schedule).encode()
            files[key+'.choices.json'] = json.dumps(choices).encode()
            files[key+'.audit.json'] = json.dumps(dict(audit, checked=checked)).encode()
            files[key+'.ready.json'] = json.dumps(row).encode()
            manifest['markers'][key] = digest(files[key+'.ready.json'])
        return files, manifest, job, spec, scripts

    def test_reversed_order_ignores_timings_and_post_update_losses(self):
        for slot in (0, 1):
            proof = reader._opening(*self.fixture(slot))
            self.assertEqual(proof['shared'], f'lane{1-slot}')
            self.assertEqual((proof['status'], proof['games'], proof['decisions']), ('matched', 432, 610))

    def test_tempo_matches_opposite_rate_orders_and_rejects_wrong_referee(self):
        import tempo_results
        for slot in (0, 1):
            args = self.fixture(slot, tempo=True)
            proof = reader._opening(*args, study=tempo_results)
            self.assertEqual(proof['fast'], f'lane{1-slot}')
            self.assertEqual((proof['status'], proof['games'], proof['steps']), ('matched', 432, 4))
            files, manifest = args[:2]
            key = 'lane1/0000.ready.json'
            row = json.loads(files[key])
            row['referee']['direct'] = False
            files[key] = json.dumps(row).encode()
            manifest['markers']['lane1/0000'] = digest(files[key])
            with self.assertRaisesRegex(ValueError, 'verifier assignment'):
                reader._opening(*args, study=tempo_results)

    def test_different_but_individually_valid_receipts(self):
        args = self.fixture(0)
        files, manifest = args[:2]
        for suffix, keys, value, field in (
            ('ready', ('log', -4, 'behavior_sha256'), '1'*64, 'behavior'),
            ('ready', ('log', -4, 'rollout_sha256'), '2'*64, 'rollout'),
            ('ready', ('log', -1, 'future_labels', 'menus_sha256'), 'f'*64, 'future_labels'),
            ('ready', ('shuffle', 'state', 'state'), 8, 'shuffle'),
            ('choices', (12, 0), 1, 'actions'),
            ('audit', ('checked', 9, 'digest'), 'e'*64, 'checked')):
            key = f'lane1/0000.{suffix}.json'
            data = node = json.loads(files[key])
            for k in keys[:-1]:
                node = node[k]
            node[keys[-1]] = value
            with self.subTest(field=field), patch.dict(files, {key: json.dumps(data).encode()}), patch.dict(
                    manifest['markers'], {'lane1/0000': digest(files['lane1/0000.ready.json'])}):
                with self.assertRaisesRegex(ValueError, 'unmatched opening fields '+field):
                    reader._opening(*args)

    def test_waits_only_for_own_sibling_and_authenticates_campaign(self):
        files, manifest, job, spec, scripts = self.fixture(0)
        name = job['name']
        path = Path(spec.root)/'attempt-check'
        log = f'dual plan {spec.root} {spec.launch}\nattempt {path}\n'
        with (patch.object(plan, '_sealed', return_value=({}, spec.course, scripts)),
              patch.object(Path, 'read_text', return_value=log) as journal,
              patch.object(Path, 'exists', lambda p: p.stem == name+'.tar'),
              patch.object(Path, 'is_file', return_value=True), patch.object(Path, 'is_symlink', return_value=False),
              patch.object(reader.published_window, 'read', return_value=(files, manifest, 'c'*64))):
            with patch.dict(manifest, count=1):
                self.assertEqual(reader.progress(path)[name]['status'], 'waiting')
            result = reader.progress(path)
            self.assertEqual(result[name]['status'], 'matched')
            self.assertEqual(result['forecast-b']['status'], 'waiting')
            journal.return_value = log.replace(spec.launch, '3'*64)
            with self.assertRaisesRegex(ValueError, 'campaign'):
                reader.progress(path)


if __name__ == '__main__':
    unittest.main()
