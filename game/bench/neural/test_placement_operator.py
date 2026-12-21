"""E1056. Exercise handoff, endpoint reuse and storage pressure on temporary data only."""
from contextlib import chdir
from copy import deepcopy
from dataclasses import replace
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import circuit_delta as transfer
import closed_generations as closed
import context_plan as prior
import context_results
import credit_live_plan
import group_clock
import peer_follow as peer
import placement_plan as plan
import placement_results
import stream_follow as follow
import stream_space as space


class PlacementOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.multiple(plan, PLAN='1'*64, LAUNCH='2'*64))
        self.folder = plan.TARGET.absolute()/('attempt-'+'e'*32)
        self.after = prior.TARGET.absolute()/space.CONTEXT_ATTEMPT
        self.folder.mkdir(parents=True)
        self.after.mkdir(parents=True)
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2, hourly_limit=1)
        self.receipt = self.after/'lease.json'
        self.receipt.write_text(json.dumps(self.lease))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.selection = self.after/'selection.json'
        self.selection.write_text(json.dumps(dict(plan=prior.LAUNCH, attempt=self.after.name)))
        self.enterContext(patch.object(space, 'CONTEXT_SELECTION', space.d.digest(self.selection)))
        self.origins = {job: dict(job='credit-'+job[-1], lane=i, update=240, rate=3e-6,
                                  checkpoint=str(i)*64, adam_steps=1000+i) for i, job in enumerate(prior.SEEDS)}
        (self.after.parent/'origins.json').write_bytes(b'originals')
        self.decode = self.enterContext(patch.object(prior.parents, 'decode', return_value=self.origins))
        self.parents = {'placement-'+name[-1]: deepcopy(record) for name, record in self.origins.items()}
        self.enterContext(patch.object(plan, '_sealed', return_value=(None, SimpleNamespace(parents=self.parents), None)))
        self.result = dict(devices=[dict(slot=i, job=job, detail=dict(parent=deepcopy(parent)))
                                    for i, (job, parent) in enumerate(self.origins.items())])
        self.proof = self.after/'context.verified.json'
        self.proof.write_text(json.dumps(self.result))
        self.report = self.enterContext(patch.object(context_results, 'report', return_value=self.result))
        self.secret = self.enterContext(patch.object(space.d, 'credentials', return_value=('test',)))
        self.enterContext(patch.object(space.d, 'archives', return_value={'scratch': SimpleNamespace(bucket=closed.BUCKET)}))

    def scope(self, verify=True):
        return space.scope(self.folder, plan.LAUNCH, self.after, self.receipt, self.lease['id'], verify_archive=verify)

    def test_handoff_requires_selected_terminal_pair_and_exact_original_optimizers(self):
        self.assertEqual(peer.predecessor('placement'), (prior.TARGET, prior.LAUNCH, self.proof.name))
        with self.assertRaisesRegex(RuntimeError, 'guarded E1056'):
            follow.retirement_plan(self.after, (), prior.LAUNCH)
        self.assertEqual(self.scope(False), (prior, self.proof.name))
        self.report.assert_not_called()
        self.assertTrue(peer.signed_off('placement', self.after, self.proof.name))
        self.scope()
        self.decode.assert_called_once_with(b'originals', prior.adapter.PARENTS)
        self.parents['placement-b']['adam_steps'] += 1
        with self.assertRaisesRegex(RuntimeError, 'E991 placement'):
            self.scope()
        self.result['devices'].reverse()
        self.proof.write_text(json.dumps(self.result))
        with self.assertRaisesRegex(RuntimeError, 'E1047 starting optimizer'):
            self.scope()
        self.proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'predecessor proof'):
            peer.signed_off('placement', self.after, self.proof.name)
        self.selection.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.scope(False)
        self.secret.assert_not_called()

    def test_separate_interval_reader_budget_and_proof(self):
        self.assertEqual(group_clock.PLACEMENT, plan.TARGET.name)
        self.assertIn(plan.TARGET.name, group_clock.EARLY_ROOTS)
        with patch.object(plan, 'read_plan', return_value=({}, [], {})):
            with self.assertRaisesRegex(RuntimeError, 'sealed placement'):
                follow.pinned(self.folder.parent, plan.LAUNCH)
        with patch.object(placement_results, 'report', return_value={'games': 69120}):
            publish = follow.terminal_reporter(self.folder)
        self.assertEqual(publish(), {'games': 69120})
        self.assertEqual(json.loads((self.folder/'placement.verified.json').read_bytes()), {'games': 69120})
        with (patch.object(peer.time, 'time', return_value=100),
              patch.object(space.d.v, 'project_deadline', side_effect=[4000, 4001, 4001]),
              patch.object(peer, 'room', side_effect=[9_999_999_999, 10_000_000_000]),
              patch.object(space.d.v, 'day_reservation') as reserve):
            for ok in (False, False, True):
                self.assertIs(peer.admit('placement', self.receipt, self.lease), ok)
            reserve.assert_called_once_with(self.receipt.parent.parent.parent, 100, 300, 1, gpus=2)

    def test_queue_admission_rejects_a_new_window_without_recovery_support(self):
        import cloud_queue
        root = self.folder.parent
        (root/'inputs.tar.gz').write_bytes(b'fixture')
        doc = dict(version=1, jobs=plan.jobs(), image=cloud_queue.IMAGE,
                   inputs=cloud_queue.digest(root/'inputs.tar.gz'))
        (root/'jobs.json').write_text(json.dumps(doc))
        with patch.object(cloud_queue, 'harness_for', return_value='unregistered.py'):
            with self.assertRaisesRegex(ValueError, 'Invalid sparse recovery job'):
                cloud_queue.plan_inputs(root)

        with patch.object(group_clock, 'PILOT_JOBS', ()):
            with self.assertRaisesRegex(ValueError, 'verification schedule'):
                cloud_queue.plan_inputs(root)
        with patch.dict(group_clock.PILOT_SCHEDULES, {root.name: 'tempo_rule'}):
            with self.assertRaisesRegex(ValueError, 'verification schedule'):
                cloud_queue.plan_inputs(root)

    def test_terminal_reader_and_optimizer_replay_both_placement_rates(self):
        import bounded_replicates as bounded
        import heads_replicates as heads
        schedule = group_clock.pilot(plan.TARGET.name)
        self.assertEqual((schedule.SEEDS, schedule.WORKLOADS), (plan.SEEDS, plan.WORKLOADS))
        for device, job in enumerate(plan.jobs()):
            with patch.object(heads.archive, '_input', side_effect=OSError('fixture')):
                with self.assertRaisesRegex(OSError, 'fixture'):
                    heads.read_archive(Path('fixture'), job, 'b'*64, extended=True, curve=True)
            for slot, lane in enumerate(plan.LANES):
                seed = plan.SEEDS[job['name']][slot]
                rate = 3e-6 if slot == device else 6e-6
                args = dict(args=job['args'][1:], worker='worker', torch='torch')
                hashes = dict.fromkeys(('experiment.json', 'scratch.pt', 'workload.json'), 'a'*64)
                proof, settings = bounded.worker(args, hashes, lane, seed, protocol=placement_results.protocol())
                self.assertEqual(settings['lr'], rate)
                self.assertEqual(float(proof['args'][proof['args'].index('--lr')+1]), rate)
                expected = dict(rate=rate, entropy=.003)
                protocol = replace(placement_results.protocol(), course=SimpleNamespace(
                    assignment=Mock(return_value=expected)))
                timer = dict(warm_rate=expected, effective_lr=rate, effective_entropy=.003, ppo_no_prefill=True)
                bounded.check_boost_timer(timer, lane, 0, protocol, seed=seed)
                with self.assertRaisesRegex(ValueError, 'treatment'):
                    bounded.check_boost_timer(dict(timer, effective_lr=rate*2), lane, 0, protocol, seed=seed)

    def test_operator_validates_placement_windows_before_publication(self):
        import cloud_queue
        import window_archive
        for job in plan.jobs():
            with self.subTest(job=job['name']):
                self.assertTrue(cloud_queue.window_job(job))
                sample = Path('frozen.tar.gz')
                with patch.object(window_archive, 'validate', return_value={'count': 1}) as validate:
                    digest = cloud_queue.check_snapshot(sample, job, False, 1)
                    validate.assert_called_once_with(sample, job, terminal=False)
                    self.assertEqual(len(digest), 64)
                    with self.assertRaisesRegex(ValueError, 'marker count'):
                        cloud_queue.check_snapshot(sample, job, False, 2)
                with patch.object(window_archive, 'validate', side_effect=ValueError('damaged contents')):
                    with self.assertRaisesRegex(ValueError, 'damaged contents'):
                        cloud_queue.check_snapshot(sample, job, True, 80)

    def test_snapshot_bounds_cannot_cross_launch_or_device_assignments(self):
        specs = plan.jobs()
        for slot, spec in enumerate(specs):
            scope = dict(job=spec['name'], plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = async_cloud.Job(plan.LAUNCH, slot, slot, spec, self.folder, SimpleNamespace(scope=scope))
            bound = async_cloud.freeze_bound(job)
            self.assertEqual(bound, 512 << 20)
            item = async_cloud.Item(job.key, job.name, 1, slot, async_cloud.filename(job.name, 1),
                                    bound, 'f'*64, True, dict(attempt=self.folder.name, count=80, md5='a'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=bound+1))
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=prior.LAUNCH))
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, spec=dict(spec, args=specs[1-slot]['args'])))

    def test_delta_includes_new_actor_and_only_lower_rate_e991_parents(self):
        fork = transfer.FORKS[plan.TARGET.name]
        launch, base, sources = transfer._route(False, False, fork)
        self.assertEqual((fork, launch, base), ('placement', credit_live_plan.LAUNCH, transfer.CREDIT_BASE))
        self.assertEqual(plan.EXE, '.neural/progress-e1054')
        originals = {}
        for slot, job in enumerate(plan.jobs()):
            args = job['args']
            local = args[args.index('--scratch')+1]
            arm = job['name'][-1]
            self.assertEqual(sources[local], f'{transfer.directory(slot, launch)}/.neural/credit-{arm}/lane{slot}/0239.pt')
            originals[local] = str(Path(f'{slot}.pt').absolute())
            Path(originals[local]).write_bytes(bytes([slot])*512)
        old, new, wire, out = map(Path, ('old', 'new', 'wire', 'out'))
        transfer._base(old, dict.fromkeys(transfer.SOURCES, b'old'))
        payload = {'bun': b'', plan.EXE: b'new actor', **{k: Path(p).read_bytes() for k, p in originals.items()}}
        with transfer.delta._publish(new, {}) as stream, tarfile.open(fileobj=stream, mode='w', format=tarfile.GNU_FORMAT) as archive:
            previous = None
            for name, data in payload.items():
                archive.addfile(transfer.delta._member(name, len(data), previous), io.BytesIO(data))
                previous = name
        info, pins = transfer.prepare(new, space.d.digest(new), old, wire, fork=fork)
        with patch.dict(transfer.FORK_SOURCES, placement=originals):
            with self.assertRaisesRegex(ValueError, 'Changed circuit parent'):
                transfer.apply(wire, old, out, pins[::-1], fork=fork)
            self.assertEqual(transfer.apply(wire, old, out, pins, fork=fork), info)
        self.assertEqual(out.read_bytes(), new.read_bytes())
        with tarfile.open(out) as archive:
            self.assertEqual(archive.getmember(plan.EXE).mode, 0o700)

    def setup_storage(self):
        self.devices = ['A', 'B']
        for where in (self.after, self.folder):
            (where/'claimed.json').write_bytes(b'claim')
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': space.d.digest(self.folder/'claimed.json')}))
        (self.folder/'selection.json').write_bytes(b'next')
        (self.after/'deployed.json').write_text(json.dumps(dict(key=prior.LAUNCH, devices=self.devices, attempt=self.after.name)))
        (self.after/'outbox').mkdir()
        (self.after/'outbox/uploads.json').write_bytes(b'journal')
        for job in prior.SEEDS:
            (self.after/(job+'.tar.gz')).write_bytes(b'archive')
        self.budget = Mock()
        self.args = Mock(), self.folder, self.after, self.devices, None, Mock(), self.budget
        self.anchor = self.enterContext(patch.object(space, 'context_space'))
        self.free = self.enterContext(patch.object(space.d, 'execute', return_value='9000000000'))

    def test_pressure_only_and_resume_requires_complete_unchanged_receipts(self):
        self.setup_storage()
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(plan.TARGET.name), 9_000_000_000)
        self.assertIs(space.retire_rounds.window_reader(space.CONTEXT), context_results)
        self.scope()
        space.placement_space(*self.args)
        self.secret.assert_not_called()
        self.anchor.assert_called_once()
        self.free.return_value = '8000000000'
        preview = dict(launch=prior.LAUNCH, seed=False, committed=False, token='b'*64,
                       slots={s: dict(files=74, missing=0, bytes=2_300_000_000) for s in '01'}, total_bytes=4_600_000_000)

        def dispatch(ssh, attempt, spec, store, *, commit=None):
            self.assertEqual((attempt, spec), (self.after, context_results.protocol()))
            ssh.get_transport()
            if commit:
                self.assertEqual(commit, preview['token'])
            return dict(preview, committed=commit is not None)

        with patch.object(space.retire_rounds, 'retire', side_effect=dispatch) as remote:
            self.free.return_value = '4000000000'
            with self.assertRaisesRegex(ValueError, 'Insufficient eligible'):
                space.placement_space(*self.args)
            self.assertFalse((self.after/'retire-window.intent.json').exists())
            self.free.return_value = '8000000000'
            space.placement_space(*self.args)
            self.scope()
            space.placement_space(*self.args)
            self.assertEqual(remote.call_count, 3)
            (self.after/'outbox/uploads.json').write_bytes(b'changed')
            with self.assertRaisesRegex(RuntimeError, 'Changed E1047 retirement'):
                self.scope(False)
            self.assertEqual(remote.call_count, 3)

    def test_claim_change_interrupted_retirement_and_staging_block_dispatch(self):
        self.setup_storage()
        self.free.return_value = '8000000000'
        with patch.object(space.retire_rounds, 'handoff') as retire:
            (self.folder/'claimed.json').write_bytes(b'other')
            with self.assertRaisesRegex(RuntimeError, 'Changed E1047'):
                space.placement_space(*self.args)
            (self.after/'retire-window.intent.json').touch()
            with self.assertRaisesRegex(RuntimeError, 'Unsafe local evidence'):
                self.scope(False)
            (self.folder/'staging.json').touch()
            with self.assertRaisesRegex(RuntimeError, 'Unexpected placement staging'):
                space.placement_space(*self.args)
            retire.assert_not_called()


if __name__ == '__main__':
    unittest.main()
