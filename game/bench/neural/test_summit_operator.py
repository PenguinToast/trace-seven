"""Guard distinct optimizer and deployment ancestry, device pairing and upload scopes."""
from contextlib import chdir
from dataclasses import replace
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_follow as after
import summit_plan as plan
import summit_results as results
import summit_window as window
import async_cloud as uploads
import circuit_delta as reuse
import cloud_queue as queue
import curve_results
import dual_queue
import paired_transcripts
import peer_follow
import ascent_plan as previous
import stream_follow
import stream_space
import terminal_pair
from test_credit_route import package


class SummitOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        package(self.root, plan.jobs())
        self.enterContext(patch.multiple(plan, LAUNCH=dual_queue.plan(self.root)[1],
                                         PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_launch_readers_and_windows_share_only_this_assignment(self):
        jobs, files = stream_follow.pinned(self.root, plan.LAUNCH)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        self.assertIs(paired_transcripts.study(self.root.name), results)
        self.assertIs(terminal_pair._reader(self.root/'attempt'), results)
        self.assertEqual(curve_results.study_for(self.root).launch, plan.LAUNCH)
        self.assertEqual(results.protocol().rounds, 240)
        for job in jobs:
            self.assertIs(queue.window_validator(job), window)
            self.assertIn(queue.digest(Path(window.__file__)), queue.window_loader(job))
        with patch.object(plan, 'PLAN', 'a'*64), self.assertRaisesRegex(RuntimeError, 'sealed summit'):
            stream_follow.pinned(self.root, plan.LAUNCH)

    def test_child_and_panel_readers_use_the_same_bound_validators(self):
        reader = terminal_pair._reader(self.root/'attempt')
        self.assertIs(reader.worker, plan.worker)
        self.assertIs(reader._inputs, reader._checked.__globals__['_inputs'])
        self.assertIs(reader._device, reader._checked.__globals__['_device'])
        self.assertIs(reader._review, reader._device.func.__globals__['_review'])
        self.assertIs(reader._review, reader.progress.__globals__['_review'])
        self.assertIs(reader._inputs, reader.progress.__globals__['_inputs'])
        self.assertIs(reader._inputs.__globals__['plan'], plan)
        self.assertIs(reader._device.func.__globals__['window'], window)

    def test_all_source_weights_are_from_ascent_and_not_the_trial(self):
        self.assertIs(plan.predecessor, previous)
        launch, base, paths = reuse._route(False, False, 'summit')
        self.assertEqual((launch, base), (previous.LAUNCH, plan.parents.INPUTS))
        self.assertEqual(set(paths), {p for _, _, p in plan.paths()})
        for name, lane, path in plan.paths():
            self.assertTrue(paths[path].endswith(f"/ascent-{name[-1]}/{lane}/0239.pt"))
        origin = previous.TARGET.absolute()/after.sequence_follow.ATTEMPT
        with patch.object(after, 'regular', side_effect=lambda p:p), \
                patch.object(after.follow.d, 'digest', return_value=after.sequence_follow.SELECTION), \
                patch.object(plan, 'build', return_value=dict(launch=plan.LAUNCH)) as build:
            after.inputs()
            build.assert_called_once_with(origin, check=True)

    def test_exact_unroll_predecessor_is_required_independently_of_parents(self):
        closed = after.previous.plan.TARGET.absolute()/after.ATTEMPT
        closed.mkdir(parents=True)
        receipt = Path.cwd()/'receipt'
        receipt.write_text('{}')
        prior = dict(sha256=after.SELECTION, plan=after.previous.plan.LAUNCH)
        args = self.root/'attempt', receipt, after.space.shared_failed.INSTANCE, closed
        bases = [(p.TARGET.absolute(), p.LAUNCH) for p in after.storage.BASES]
        with patch.object(stream_follow, 'predecessor', return_value=prior), \
                patch.object(stream_follow, 'check_bases', return_value=bases) as chain:
            self.assertEqual(after.contract(*args), (closed/'unroll.verified.json', after.previous.report))
            chain.return_value = bases[:-1]
            with self.assertRaisesRegex(RuntimeError, 'staging bases'):
                after.contract(*args)
            prior['plan'] = previous.LAUNCH
            with self.assertRaisesRegex(ValueError, 'assignment'):
                after.contract(*args)

    def test_missing_earlier_retirement_prevents_claim(self):
        closed = after.previous.plan.TARGET.absolute()/after.ATTEMPT
        closed.mkdir(parents=True)
        receipt = Path.cwd()/'receipt'
        receipt.write_text('{}')
        devices = ['GPU-A', 'GPU-B']
        import json
        (closed/'deployed.json').write_text(json.dumps(
            dict(key=after.previous.plan.LAUNCH, devices=devices, attempt=closed.name)))
        args = self.root/'attempt', receipt, plan.LAUNCH, after.space.shared_failed.INSTANCE, closed
        with patch.object(after, 'contract', return_value=(None, None)), patch.object(after, 'inputs'), \
                patch.object(after, 'decision'), patch.object(after.prior, 'safe'), \
                patch.object(after.peer, 'admit') as admit, \
                patch.object(after.storage, 'previous_cleanup', side_effect=ValueError('missing Reach')) as verify:
            with self.assertRaisesRegex(ValueError, 'missing Reach'):
                after.gate(*args)
            verify.assert_called_once_with(closed, devices)
            admit.assert_not_called()

    def test_transfer_and_storage_reserves_match_other_long_runs(self):
        self.assertEqual(stream_space.upload_limit(self.root.name), 2_000_000_000)
        receipt = self.root/'lease.json'
        lease = {'hourly_limit': 1.2}
        with patch.object(peer_follow.follow.d.v, 'project_deadline', return_value=1e12), \
                patch.object(peer_follow.follow.d.v, 'day_reservation') as reserve, \
                patch.object(peer_follow, 'room', side_effect=[9_999_999_999, 10_000_000_000]):
            self.assertFalse(peer_follow.admit('summit', receipt, lease))
            reserve.assert_not_called()
            self.assertTrue(peer_follow.admit('summit', receipt, lease))
            self.assertEqual(reserve.call_args.args[-2:], (300, 1.2))
            self.assertEqual(reserve.call_args.kwargs, {'gpus': 2})

    def test_wrong_lane_or_unroll_weights_cannot_be_restored(self):
        import unroll_registration
        parents = plan.parents
        with patch.object(parents.source, '_restore') as restore:
            for job, seeds in plan.SEEDS.items():
                trial = 'unroll-'+job[-1]
                for i, lane in enumerate(parents.LANES):
                    rate = plan.adapter.rate(job, i)
                    args = SimpleNamespace(output=Path(job)/lane)
                    original = dict(seed=seeds[i], rate=rate, parent={'rate': rate})
                    parents.restore(None, None, None, args, original)
                    for altered in (dict(seed=seeds[1-i]), dict(rate=rate*2),
                                    dict(seed=unroll_registration.SEEDS[trial][i])):
                        with self.assertRaises(ValueError):
                            parents.restore(None, None, None, args, original | altered)
            self.assertEqual(restore.call_count, 4)

    def test_manifest_needs_matching_parent_report_and_content(self):
        with patch.object(plan.parents.source, 'seal', return_value=(b'wrong snapshot', {})) as seal:
            with patch.object(plan.parents, 'REPORT', 'c'*64), self.assertRaisesRegex(ValueError, 'terminal'):
                plan.parents.seal(Path('unused'))
            seal.assert_not_called()
            with patch.object(plan.parents, 'REPORT', plan.parents.source.report), \
                    self.assertRaisesRegex(ValueError, 'manifest'):
                plan.parents.seal(Path('unused'))

    def test_768_mib_freeze_is_confined_to_validated_jobs(self):
        size = 768 << 20
        folder = self.root/('attempt-'+'3'*32)
        for i, spec in enumerate(plan.jobs()):
            name = spec['name']
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = uploads.Job(plan.LAUNCH, i, i, spec, folder, SimpleNamespace(scope=scope))
            self.assertEqual(uploads.freeze_bound(job), size)
            item = uploads.Item(job.key, name, 1, i, uploads.filename(name, 1), size, 'f'*64, True,
                                dict(attempt=folder.name, count=480, md5='a'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=size+1))
            for changed in (replace(job, key=previous.LAUNCH), replace(job, spec=dict(spec, args=[]))):
                with self.assertRaises(ValueError):
                    uploads.freeze_bound(changed)
