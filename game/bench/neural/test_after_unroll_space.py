"""E1314. Verify the three handoffs in a temporary tree without any network I/O."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_unroll_space as study
import summit_plan
import summit_space as s
import test_after_cadence_space
import test_summit_space


class AfterUnrollSpace(unittest.TestCase):
    dispatch = test_summit_space.SummitSpace.dispatch
    test_never_repeat_interrupted_commit = test_summit_space.SummitSpace.test_never_repeat_interrupted_commit
    test_insufficient_space_never_commits = test_summit_space.SummitSpace.test_insufficient_space_never_commits
    test_wrong_worker_route_or_missing_supervision_refuses_dispatch = (
        test_summit_space.SummitSpace.test_wrong_worker_route_or_missing_supervision_refuses_dispatch)

    def setUp(self):
        # Replay the actual E1304 and E1306 receipt writers with mocked
        # storage and claims. Only the Unroll archives may be retired now.
        self.enterContext(redirect_stdout(StringIO()))
        old = self.old = test_after_cadence_space.AfterCadenceSpace()
        self.addCleanup(old.doCleanups)
        old.setUp()
        old.prepare()
        prior = self.prior = old.prior
        self.after = old.folder
        self.folder = summit_plan.TARGET.absolute()/('attempt-'+'e'*32)
        self.proof = self.after/'unroll.verified.json'
        self.intent = self.after/'retire-window.intent.json'
        self.output = self.folder/'retired-unroll.json'
        self.bases = [(plan.TARGET.absolute(), plan.LAUNCH) for plan in study.BASES]
        packages = (self.folder.parent/name for name in s.PACKAGE)
        for path in (self.folder/'selection.json', self.folder/'claimed.json', self.after/'load.jsonl',
                     *packages, *s.records(s.source, self.after)):
            path.parent.mkdir(exist_ok=True, parents=True)
            if not path.exists():
                path.write_text(path.name)
        stream = prior.receipt.with_suffix('.stream')
        token = dict(s._read(stream), claimed=str(self.folder/'claimed.json'),
                     campaign=s.d.digest(self.folder/'selection.json'))
        stream.write_text(json.dumps(token))
        (self.after/'deployed.json').write_text(json.dumps(
            dict(key=s.source.LAUNCH, devices=prior.devices, attempt=self.after.name)))
        self.proof.write_text('verified')
        self.decision, self.reader = Mock(), Mock()
        pilot = SimpleNamespace(ATTEMPT=self.after.name, SELECTION=s.d.digest(self.after/'selection.json'),
                                plan=summit_plan, storage=study, decision=self.decision,
                                contract=Mock(return_value=(self.proof, self.reader)))
        self.enterContext(patch.dict(sys.modules, after_unroll=pilot))
        self.enterContext(patch.object(s.follow, 'staging_bases', return_value=self.bases))
        self.enterContext(patch.object(s.follow, 'pin_sequence', return_value=token['campaign']))
        self.store = prior.store
        self.store.run = s.space.UNROLL
        self.preview = dict(prior.preview, launch=s.source.LAUNCH, token='c'*64)
        self.retire = self.enterContext(patch.object(s.retire_rounds, 'retire', side_effect=self.dispatch))

    def prepare(self):
        p = self.prior
        study.prepare(p.ssh, self.folder, summit_plan.LAUNCH, self.after, p.receipt, p.lease,
                      p.devices, None, Mock(), p.budget)

    def test_recheck_chain_and_reuse_receipts_after_staging(self):
        self.prepare()
        self.decision.assert_called_once_with(self.proof, self.reader)
        row = s._read(self.output)
        self.assertEqual((row['launch'], row['bytes']), (summit_plan.LAUNCH, self.preview['total_bytes']))
        for root, _ in [*self.bases, self.old.bases[-1], self.prior.bases[-1]]:
            path = root/'inputs.tar.gz'
            self.assertEqual(row['files'][str(path)], s.d.digest(path))
        (self.folder/'staging.json').write_text('{}')
        self.prepare()
        (self.after/'unroll-b.tar.gz').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'retirement receipts'):
            self.prepare()
        self.assertEqual(self.retire.call_count, 2)

    def test_reject_other_routes_before_dispatch(self):
        self.assertEqual([p.name for p, _ in self.bases], [s.space.UNROLL, s.space.CADENCE,
                                                          s.space.SEQUENCE, s.space.ASCENT])
        legacy = [(plan.TARGET.absolute(), plan.LAUNCH) for plan in s.BASES]
        with self.assertRaisesRegex(RuntimeError, 'staging bases'):
            s.check_bases(self.bases)
        for bases in (legacy, self.bases[::-1], self.bases[:-1], [*self.bases[:3], legacy[-1]]):
            with patch.object(s.follow, 'staging_bases', return_value=bases), \
                    self.assertRaisesRegex(RuntimeError, 'staging bases'):
                self.prepare()
        self.decision.side_effect = ValueError('Unroll screen')
        with self.assertRaisesRegex(ValueError, 'Unroll screen'):
            self.prepare()
        self.retire.assert_not_called()

    def test_prior_evidence_includes_both_reserved_packages_and_terminal_archives(self):
        for path, label in ((self.old.bases[-1][0]/'inputs.tar.gz', 'Sequence'),
                            (self.prior.bases[-1][0]/'inputs.tar.gz', 'Sequence'),
                            (self.old.after/'cadence-a.tar.gz', 'Cadence'),
                            (self.old.proof, 'Cadence')):
            original = path.read_bytes()
            path.write_bytes(b'changed')
            with self.subTest(path=path), self.assertRaisesRegex(RuntimeError, 'Changed '+label+' retirement'):
                self.prepare()
            path.write_bytes(original)
        self.old.output.unlink()
        with self.assertRaisesRegex(RuntimeError, 'incomplete Cadence'):
            self.prepare()
        self.retire.assert_not_called()

    def test_changed_cadence_receipt_stops_commit(self):
        def change(*args, **kwargs):
            if kwargs.get('commit'):
                self.old.output.write_bytes(b'changed size')
            return self.dispatch(*args, **kwargs)

        self.retire.side_effect = change
        with self.assertRaisesRegex(RuntimeError, 'Unroll handoff'):
            self.prepare()
        self.assertFalse(self.intent.exists())


class ArchivedTapeReserve(unittest.TestCase):
    def setUp(self):
        from contextlib import chdir
        from tempfile import TemporaryDirectory
        import after_unroll
        import sequence_follow
        import sequence_space
        import unroll_reclaim

        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = summit_plan.TARGET.absolute()/'attempt-new'
        self.folder.mkdir(parents=True)
        self.evidence = self.folder.parent.parent/('reclaim-e1315-'+after_unroll.ATTEMPT)
        self.evidence.mkdir()
        plan = sequence_space.source
        old = plan.TARGET.absolute()/sequence_follow.ATTEMPT
        old.mkdir(parents=True)
        devices = ['a', 'b']
        (old/'selection.json').write_bytes(b'original')
        self.report = old/'ascent.verified.json'
        self.report.write_bytes(b'verified')
        s._save(old/'deployed.json', dict(key=plan.LAUNCH, devices=devices, attempt=old.name))
        self.enterContext(patch.object(study, 'ASCENT_REPORT', s.d.digest(self.report)))
        self.enterContext(patch.object(sequence_follow, 'SELECTION', s.d.digest(old/'selection.json')))
        slot = dict(files=10, bytes=18, missing=0)
        self.enterContext(patch.object(unroll_reclaim, 'expected', return_value=slot))
        for suffix in ('preview', 'done'):
            s._save(self.evidence/(plan.TARGET.name+'.'+suffix+'.json'),
                    dict(launch=plan.LAUNCH, slots={'0': slot, '1': slot}, total_bytes=36,
                         seed=False, committed=suffix == 'done'))
        store = SimpleNamespace(bucket=s.closed.BUCKET, run=s.space.ASCENT, lane='scratch')
        self.enterContext(patch.object(s.d, 'archives', return_value=dict(scratch=store)))
        self.measure = self.enterContext(patch.object(s.d, 'execute', return_value='4712345678'))
        batches = []
        for i in range(10):
            slots = {'0': dict(files=144 + int(i < 5), bytes=55_000_000, missing=0),
                     '1': dict(files=144, bytes=55_000_000, missing=0)}
            if i == 0:
                slots['1']['bytes'] += study.ASCENT_BYTES-1_100_000_000
            batches.append(dict(launch=plan.LAUNCH, committed=False, seed=False,
                                token='e'*64, slots=slots, total_bytes=sum(v['bytes'] for v in slots.values())))
        pins = {k: s.d.digest(old/k) for k in ('ascent.verified.json','deployed.json','selection.json')}
        self.preview = dict(launch=plan.LAUNCH, batches=batches, proof=pins, committed=False,
                            files=2885, total_bytes=study.ASCENT_BYTES)
        self.retire = self.enterContext(patch.object(s.retire_tapes, 'retire',
                                       side_effect=[self.preview, dict(self.preview, committed=True)]))
        self.args = Mock(), self.folder, devices, 'secret', Mock(), Mock()

    def test_reserve_triggers_once_and_uses_measured_space(self):
        limit = 9_000_000_000
        safe = limit-148*29_000_000
        self.assertEqual(study.headroom(*self.args, safe, limit), safe)
        self.retire.assert_not_called()
        self.assertEqual(study.headroom(*self.args, safe-1, limit), 4712345678)
        self.assertEqual(self.retire.call_args.kwargs['preview'], self.preview)
        self.assertEqual(list(self.folder.iterdir()), [])
        with self.assertRaisesRegex(RuntimeError, 'earlier tape'):
            study.headroom(*self.args, safe-1, limit)
        self.assertEqual(self.retire.call_count, 2)

    def test_changed_report_or_wrong_inventory_cannot_commit(self):
        self.report.write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'Changed Ascent'):
            study.headroom(*self.args, 3_700_000_000, 9_000_000_000)
        self.retire.assert_not_called()
        self.report.write_bytes(b'verified')
        self.preview['files'] -= 1
        self.preview['batches'][0]['slots']['0']['files'] -= 1
        with self.assertRaisesRegex(RuntimeError, 'Unexpected Ascent tape'):
            study.headroom(*self.args, 3_700_000_000, 9_000_000_000)
        self.retire.assert_called_once()
        self.measure.assert_not_called()


if __name__ == '__main__':
    unittest.main()
