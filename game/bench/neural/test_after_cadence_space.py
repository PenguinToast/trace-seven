"""E1306. Exercise the Cadence to Unroll handoff in a temporary tree."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cadence_space as s
import test_ascent_space
import test_cadence_space
import test_unroll_space
import unroll_plan


class AfterCadenceSpace(unittest.TestCase):
    # Exercise the real physical allowlist for both Cadence jobs.
    test_retention = s._bind(test_ascent_space.AscentSpace.test_active_window_protocol_and_all_retained_checkpoints,
                             a=s)
    dispatch = s._bind(test_unroll_space.UnrollSpace.dispatch, s=s)
    test_never_repeat_interrupted_commit = test_unroll_space.UnrollSpace.test_never_repeat_interrupted_commit

    def setUp(self):
        # Produce the Sequence receipt with the original Cadence writer.
        launch = s.source.LAUNCH
        p = self.prior = test_cadence_space.CadenceSpace()
        self.addCleanup(p.doCleanups)
        p.setUp()
        self.enterContext(patch.object(s.source, 'LAUNCH', launch))
        p.key = launch
        p.prepare()
        self.after = p.folder
        self.folder = unroll_plan.TARGET.absolute()/('attempt-'+'d'*32)
        self.proof = self.after/'cadence.verified.json'
        self.intent = self.after/'retire-window.intent.json'
        self.output = self.folder/'retired-cadence.json'
        self.bases = [(plan.TARGET.absolute(), plan.LAUNCH) for plan in s.BASES]
        packages = (self.folder.parent/name for name in s.PACKAGE)
        for path in (self.folder/'selection.json', self.folder/'claimed.json', self.after/'load.jsonl',
                     *packages, *s.records(s.source, self.after)):
            path.parent.mkdir(exist_ok=True, parents=True)
            if not path.exists():
                path.write_text(path.name)
        stream = p.receipt.with_suffix('.stream')
        token = dict(s._read(stream), claimed=str(self.folder/'claimed.json'),
                     campaign=s.d.digest(self.folder/'selection.json'))
        stream.write_text(json.dumps(token))
        (self.after/'deployed.json').write_text(json.dumps(
            dict(key=launch, devices=p.devices, attempt=self.after.name)))
        self.proof.write_text('verified')
        self.decision = Mock()
        self.reader = Mock()
        pilot = SimpleNamespace(ATTEMPT=self.after.name, SELECTION=s.d.digest(self.after/'selection.json'),
                                plan=unroll_plan, contract=Mock(return_value=(self.proof, self.reader)),
                                decision=self.decision)
        self.enterContext(patch.dict(sys.modules, after_cadence=pilot))
        self.enterContext(patch.object(s.follow, 'staging_bases', return_value=self.bases))
        self.enterContext(patch.object(s.follow, 'pin_sequence', return_value=token['campaign']))
        self.store = p.store
        self.store.run = s.space.CADENCE
        self.preview = dict(p.preview, launch=launch, token='b'*64)
        self.retire = self.enterContext(patch.object(s.retire_rounds, 'retire', side_effect=self.dispatch))

    def prepare(self):
        p = self.prior
        s.prepare(p.ssh, self.folder, unroll_plan.LAUNCH, self.after, p.receipt, p.lease,
                  p.devices, None, Mock(), p.budget)

    def test_reattach_checks_both_handoffs_including_the_former_fourth_base(self):
        self.prepare()
        self.decision.assert_called_once_with(self.proof, self.reader)
        row = s._read(self.output)
        self.assertEqual((row['launch'], row['bytes']), (unroll_plan.LAUNCH, self.preview['total_bytes']))
        for root, _ in [*self.bases, self.prior.bases[-1]]:
            self.assertEqual(row['files'][str(root/'inputs.tar.gz')], s.d.digest(root/'inputs.tar.gz'))
        (self.folder/'staging.json').write_text('{}')
        self.prepare()
        (self.after/'cadence-b.tar.gz').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'retirement receipts'):
            self.prepare()
        self.assertEqual(self.retire.call_count, 2)

    def test_require_verified_replication_and_exact_bases(self):
        self.assertEqual([p.name for p, _ in self.bases], [s.space.CADENCE, s.space.SEQUENCE,
                                                          s.space.ASCENT, s.space.STITCH])
        for bases in (self.prior.bases, self.bases[::-1], [*self.bases[:-1], (self.bases[-1][0], unroll_plan.LAUNCH)]):
            with patch.object(s.follow, 'staging_bases', return_value=bases), \
                    self.assertRaisesRegex(RuntimeError, 'staging bases'):
                self.prepare()
        self.decision.side_effect = ValueError('changed replication')
        with self.assertRaisesRegex(ValueError, 'changed replication'):
            self.prepare()
        self.retire.assert_not_called()

    def test_changed_prior_inputs_or_interrupted_earlier_retirement(self):
        reach = self.prior.bases[-1][0]/'inputs.tar.gz'
        reach.write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'Changed Sequence retirement'):
            self.prepare()
        reach.write_text(reach.name)
        self.prior.output.unlink()
        with self.assertRaisesRegex(RuntimeError, 'incomplete Sequence'):
            self.prepare()
        self.retire.assert_not_called()

    def test_recheck_both_launches_before_commit(self):
        for path in (self.folder.parent/'origins.json', self.prior.output, self.after/'outbox/uploads.json'):
            original = path.read_bytes()

            def change(*args, **kwargs):
                if kwargs.get('commit'):
                    path.write_bytes(b'changed size')
                return self.dispatch(*args, **kwargs)

            self.retire.side_effect = change
            with self.subTest(path=path), self.assertRaisesRegex(RuntimeError, 'Cadence handoff'):
                self.prepare()
            self.assertFalse(self.intent.exists())
            path.write_bytes(original)

    def test_reject_changed_scope_or_missing_watchdog(self):
        with patch.object(s.cloud_queue, 'span_job', return_value=True), \
                self.assertRaisesRegex(RuntimeError, 'online retirement'):
            self.prepare()
        with patch.object(s.d.v, 'watching', return_value=False), \
                self.assertRaisesRegex(RuntimeError, 'Cadence handoff'):
            self.prepare()
        self.store.run = s.space.SEQUENCE
        with self.assertRaisesRegex(RuntimeError, 'Wrong Cadence archive'):
            self.prepare()
        self.retire.assert_not_called()

    def test_insufficient_space_never_commits(self):
        self.prior.free.return_value = str(9_000_000_000 - self.preview['total_bytes'] - 1)
        with self.assertRaisesRegex(ValueError, 'Insufficient eligible'):
            self.prepare()
        self.retire.assert_called_once()
        self.assertFalse(self.intent.exists())


class CadenceReadback(unittest.TestCase):
    def test_changed_second_archive_after_preview_never_sends_commit(self):
        import test_retire_rounds
        fixture = test_retire_rounds.WindowRetirement()
        self.addCleanup(fixture.doCleanups)
        import window_archive
        snapshot = window_archive.native_snapshot
        jobs = {job['name']: job for job in s.source.jobs()}

        def seal(job, *args):
            # Use the exact job spec for the snapshot, manifest and
            # assignment instead of the generic fixture's sample paths.
            job.update(jobs[job['name']])
            return snapshot(job, *args)

        with patch.object(window_archive, 'native_snapshot', seal):
            fixture.prepare(s.retire_rounds.window_reader(s.space.CADENCE))

        def preview(ssh, command, launch, seed, commit):
            self.assertIsNone(commit)
            ssh.get_transport()
            # Corrupt only the second worker's remote body. Receipts, local
            # bytes and the object's ETag still match the successful preview.
            archive = fixture.archive
            self.assertEqual(fixture.rows[-1]['item']['job'], 'cadence-b')
            fixture.store.client.corrupt = archive._payload(fixture.rows[-1]['record'])
            slots = {i: dict(files=74, missing=0, bytes=74*31_000_000) for i in ('0', '1')}
            return dict(launch=launch, seed=False, committed=False, token='a'*64, slots=slots,
                        total_bytes=148*31_000_000)

        fixture.dispatch.side_effect = preview
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            s.retire_rounds.handoff(Mock(), fixture.attempt, fixture.spec, fixture.store, ['a', 'b'], Mock())
        fixture.dispatch.assert_called_once()
        self.assertFalse((fixture.attempt/'retire-window.intent.json').exists())


if __name__ == '__main__':
    unittest.main()
