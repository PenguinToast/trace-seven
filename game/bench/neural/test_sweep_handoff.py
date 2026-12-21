"""E1100. The lease follows E1056 while all four optimizers follow E1027."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_plan as source
import circuit_delta as transfer
import closed_generations
import placement_plan as prior
import placement_results
import stream_space as space
import sweep_plan as plan


class SweepHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = plan.TARGET.absolute()/('attempt-'+'d'*32)
        self.folder.mkdir(parents=True)
        self.after = prior.TARGET.absolute()/space.PLACEMENT_ATTEMPT
        self.earlier = source.TARGET.absolute()/space.CACHE_ATTEMPT
        for attempt, parent, pin in ((self.after, prior, 'PLACEMENT_SELECTION'),
                                     (self.earlier, source, 'CACHE_SELECTION')):
            attempt.mkdir(parents=True)
            selected = attempt/'selection.json'
            selected.write_text(json.dumps(dict(plan=parent.LAUNCH, attempt=attempt.name)))
            self.enterContext(patch.object(space, pin, space.d.digest(selected)))
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2)
        self.receipt = self.after/'lease.json'
        self.receipt.write_text(json.dumps(self.lease))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.proof = self.after/'placement.verified.json'
        trial = dict(games=69120)
        self.proof.write_text(json.dumps(trial))
        self.verify = self.enterContext(patch.object(placement_results, 'report', return_value=trial))
        self.credentials = self.enterContext(patch.object(space.d, 'credentials', return_value=('test',)))
        store = SimpleNamespace(bucket=closed_generations.BUCKET)
        self.enterContext(patch.object(space.d, 'archives', return_value={'scratch': store}))
        self.devices = ['left', 'right']

    def evidence(self):
        self.parents, devices = {}, []
        for slot, name in enumerate(plan.SEEDS):
            job, archive = 'cache-'+name[-1], 'ef'[slot]*64
            pair = self.parents[name] = {}
            stats = {}
            for lane in (0, 1):
                i = 2*slot + lane
                key = f'lane{lane}'
                row = pair[key] = dict(job=job, lane=lane, update=240, archive=archive, checkpoint='abcd'[i]*64,
                                       seed=17+i, initial=str(i)*64, rate=(3e-6, 6e-6)[slot ^ lane], adam_steps=500_000+i)
                stats[key] = dict(steps=row['adam_steps'], seed=row['seed'], rate=row['rate'], parent=row['initial'])
            devices.append(dict(slot=slot, job=job, archive=archive, training=stats,
                                endpoints={k: row['checkpoint'] for k, row in pair.items()}))
        report = dict(games=414720, devices=devices)
        self.report = self.earlier/'cache.verified.json'
        self.report.write_text(json.dumps(report))
        self.enterContext(patch.object(plan.parents, 'REPORT', space.d.digest(self.report)))
        self.manifest = self.folder.parent/'origins.json'
        self.manifest.write_bytes(plan.parents.canonical(dict(
            report=plan.parents.digest(plan.parents.canonical(report)), parents=self.parents)))
        signed = dict(origins=space.d.digest(self.manifest))
        self.enterContext(patch.object(plan, '_sealed', return_value=(signed, SimpleNamespace(parents=self.parents), {})))

    def prepare(self):
        space.prepare(None, self.folder, plan.LAUNCH, self.after, self.receipt, self.lease,
                      self.devices, None, lambda: None, None)

    def test_lease_and_training_proofs_are_independent(self):
        self.evidence()
        self.prepare()
        self.verify.assert_called_once_with(self.after)
        for pair in self.parents.values():
            for row in pair.values():
                for field in ('lane', 'checkpoint', 'archive', 'update', 'rate', 'seed', 'initial', 'adam_steps'):
                    with patch.dict(row, {field: None}), self.assertRaisesRegex(RuntimeError, 'E1027 optimizer'):
                        self.prepare()
        for path, message in [(self.proof, 'Changed streaming predecessor'), (self.report, 'E1027 terminal'),
                              (self.manifest, 'E1027 training proof'), (self.after/'selection.json', 'Wrong stream'),
                              (self.earlier/'selection.json', 'E1027 training attempt')]:
            data = path.read_bytes()
            path.write_bytes(b'{}')
            with self.assertRaisesRegex(RuntimeError, message):
                self.prepare()
            path.write_bytes(data)
        self.credentials.assert_not_called()

    def storage(self):
        self.evidence()
        for attempt in (self.after, self.folder):
            (attempt/'claimed.json').write_bytes(b'claim')
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': space.d.digest(self.folder/'claimed.json')}))
        (self.folder/'selection.json').write_bytes(b'next')
        (self.after/'deployed.json').write_text(json.dumps(dict(key=prior.LAUNCH, devices=self.devices, attempt=self.after.name)))
        (self.after/'outbox').mkdir()
        (self.after/'outbox/uploads.json').write_bytes(b'journal')
        for name in prior.SEEDS:
            (self.after/(name+'.tar.gz')).write_bytes(b'archive')
        self.args = Mock(), self.folder, self.after, self.devices, None, Mock(), Mock()
        self.free = self.enterContext(patch.object(space.d, 'execute', return_value='9000000000'))
        self.enterContext(patch.object(space, 'context_space', side_effect=AssertionError('unrelated cleanup')))

    def test_pressure_requires_sufficient_closed_placement_intermediates_and_stable_receipts(self):
        self.storage()
        self.assertEqual(space.LIVE_BYTES + space.upload_limit(plan.TARGET.name), 9_000_000_000)
        self.assertIs(space.retire_rounds.window_reader(prior.TARGET.name), placement_results)
        self.prepare()
        space.sweep_space(*self.args)
        self.credentials.assert_not_called()

        def dispatch(ssh, attempt, spec, store, *, commit=None):
            self.assertEqual((attempt, spec), (self.after, placement_results.protocol()))
            ssh.get_transport()
            if commit is not None:
                self.assertEqual(commit, 'b'*64)
            return dict(launch=prior.LAUNCH, seed=False, committed=commit is not None, token='b'*64,
                        slots={s: dict(files=74, missing=0, bytes=2_300_000_000) for s in '01'}, total_bytes=4_600_000_000)

        with patch.object(space.retire_rounds, 'retire', side_effect=dispatch) as remote:
            self.free.return_value = '4000000000'
            with self.assertRaisesRegex(ValueError, 'Insufficient eligible'):
                space.sweep_space(*self.args)
            self.assertFalse((self.after/'retire-window.intent.json').exists())
            self.free.return_value = '8000000000'
            space.sweep_space(*self.args)
            self.prepare()
            space.sweep_space(*self.args)
            self.assertTrue((self.folder/'retired-placement.json').is_file())
            (self.after/'outbox/uploads.json').write_bytes(b'drift')
            with self.assertRaisesRegex(RuntimeError, 'Changed E1056 retirement'):
                self.prepare()
            self.assertEqual(remote.call_count, 3)

    def test_interrupted_retirement_wrong_owner_and_started_deployment_fail_closed(self):
        self.storage()
        self.free.return_value = '8000000000'
        with patch.object(space.retire_rounds, 'handoff') as retire:
            self.devices.reverse()
            with self.assertRaisesRegex(RuntimeError, 'Changed E1056'):
                space.sweep_space(*self.args)
            self.devices.reverse()
            (self.folder/'claimed.json').write_bytes(b'wrong')
            with self.assertRaisesRegex(RuntimeError, 'Changed E1056'):
                space.sweep_space(*self.args)
            (self.after/'retire-window.intent.json').touch()
            with self.assertRaisesRegex(RuntimeError, 'Unsafe local evidence'):
                self.prepare()
            (self.folder/'staging.json').touch()
            with self.assertRaisesRegex(RuntimeError, 'Unexpected sweep staging'):
                space.sweep_space(*self.args)
            retire.assert_not_called()

    def test_delta_uses_each_cache_lane_and_never_substitutes_placement(self):
        fork = transfer.FORKS[plan.TARGET.name]
        launch, prior_input, sources = transfer._route(False, False, fork)
        self.assertEqual((launch, prior_input), (source.LAUNCH, plan.parents.INPUTS))
        self.assertEqual(plan.EXE, '.neural/progress-e1054')
        roots = {job: space.d.directory_for(launch, str(i)) for i, job in enumerate(source.SEEDS)}
        expected = {path: f'{roots[old]}/.neural/{old}/{lane}/0239.pt'
                    for job, lane, path in plan.paths() for old in [job.replace('sweep-', 'cache-')]}
        self.assertEqual(len(expected), 4)
        self.assertEqual(sources, expected)
        args = (None, 'ssh', space.d.directory_for(plan.LAUNCH, 'inputs'), plan.TARGET/'inputs.tar.gz',
                'a'*64, [(prior.TARGET, prior.LAUNCH)], None)
        with patch.object(space.d, 'execute') as command:
            self.assertEqual(transfer.stage_delta(*args), ('ssh', None))
            command.assert_not_called()


if __name__ == '__main__':
    unittest.main()
