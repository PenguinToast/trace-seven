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
import advance_follow as after
import advance_plan as plan
import advance_results as results
import advance_window as window
import async_cloud as uploads
import circuit_delta as reuse
import cloud_queue as queue
import curve_results
import dual_queue
import paired_transcripts
import peer_follow
import traverse_plan as previous
import stream_follow
import stream_space
import terminal_pair
from test_credit_route import package


class AdvanceOperator(unittest.TestCase):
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
        with patch.object(plan, 'PLAN', 'a'*64), self.assertRaisesRegex(RuntimeError, 'sealed advance'):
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

    def test_all_source_weights_are_from_traverse_and_not_the_trial(self):
        self.assertIs(plan.predecessor, previous)
        launch, base, paths = reuse._route(False, False, 'advance')
        self.assertEqual((launch, base), (previous.LAUNCH, plan.parents.INPUTS))
        self.assertEqual(set(paths), {p for _, _, p in plan.paths()})
        for name, lane, path in plan.paths():
            self.assertTrue(paths[path].endswith(f"/traverse-{name[-1]}/{lane}/0239.pt"))

    def test_planning_handoff_does_not_replace_ordinary_weights(self):
        receipt = self.root/'lease.json'
        receipt.write_text('{}')
        origin = previous.TARGET.absolute()/plan.parents.ATTEMPT
        origin.mkdir(parents=True)
        folder = self.root/('attempt-'+'3'*32)
        second = after.fork_plan.TARGETS[1].absolute()/after.ATTEMPT
        second.mkdir(parents=True)
        instance = after.space.shared_failed.INSTANCE
        bases = [(after.fork_plan.TARGETS[i].absolute(), after.fork_plan.PINS[i][1]) for i in (1, 0)]
        bases.append((previous.TARGET.absolute(), previous.LAUNCH))
        with patch.object(after.follow, 'predecessor') as check, patch.object(
                after.follow, 'check_bases', return_value=bases):
            with self.assertRaisesRegex(ValueError, 'handoff'):
                after.contract(folder, receipt, instance, origin)
            check.assert_not_called()
            check.return_value = dict(sha256=after.SELECTION, plan=after.fork_plan.PINS[1][1])
            proof, _ = after.contract(folder, receipt, instance, second)
            self.assertEqual(proof, second/'forksecond.verified.json')
            bases[2] = bases[0]
            with self.assertRaisesRegex(ValueError, 'history'):
                after.contract(folder, receipt, instance, second)
            check.return_value['sha256'] = '0'*64
            with self.assertRaisesRegex(ValueError, 'selection'):
                after.contract(folder, receipt, instance, second)
        self.assertFalse(folder.exists())

    def test_no_claim_until_second_report_reproduces(self):
        proof = self.root/'forksecond.verified.json'
        proof.write_bytes(b'{"games":414720}')
        with patch.object(after, 'contract', return_value=(proof, lambda _: dict(games=1))), \
                patch.object(after, 'inputs') as verify:
            with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
                after.gate(self.root/'attempt', None, plan.LAUNCH, None, None)
            verify.assert_not_called()

    def test_transfer_and_storage_reserves_match_other_long_runs(self):
        self.assertEqual(stream_space.upload_limit(self.root.name), 2_000_000_000)
        receipt = self.root/'lease.json'
        lease = {'hourly_limit': 1.2}
        with patch.object(peer_follow.follow.d.v, 'project_deadline', return_value=1e12), \
                patch.object(peer_follow.follow.d.v, 'day_reservation') as reserve, \
                patch.object(peer_follow, 'room', side_effect=[9_999_999_999, 10_000_000_000]):
            self.assertFalse(peer_follow.admit('advance', receipt, lease))
            reserve.assert_not_called()
            self.assertTrue(peer_follow.admit('advance', receipt, lease))
            self.assertEqual(reserve.call_args.args[-2:], (300, 1.2))
            self.assertEqual(reserve.call_args.kwargs, {'gpus': 2})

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
