"""E1293. Run both handoffs in a temporary tree with no network access."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_follow as pilot
import summit_space as s
import test_ascent_space
import test_unroll_space


class SummitSpace(unittest.TestCase):
    # Enumerate all eligible and retained paths against the real E1278 jobs.
    test_retention = s._bind(test_ascent_space.AscentSpace.test_active_window_protocol_and_all_retained_checkpoints,
                             a=s)

    def setUp(self):
        # Produce a genuine E1278 receipt instead of constructing it using
        # the reader under test. Keep its temporary directory and fake I/O.
        launch = s.source.LAUNCH
        prior = test_unroll_space.UnrollSpace()
        self.addCleanup(prior.doCleanups)
        prior.setUp()
        self.enterContext(patch.object(s.source, 'LAUNCH', launch))
        prior.key = launch
        prior.prepare()
        self.prior = prior
        self.after = prior.folder
        self.key = 'c'*64
        self.folder = pilot.plan.TARGET.absolute()/('attempt-'+'d'*32)
        self.proof = self.after/'unroll.verified.json'
        self.intent = self.after/'retire-window.intent.json'
        self.output = self.folder/'retired-unroll.json'
        self.bases = [(p.TARGET.absolute(), p.LAUNCH) for p in s.BASES]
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
            dict(key=launch, devices=prior.devices, attempt=self.after.name)))
        self.report = Mock(return_value=dict(replication=dict(passes=False)))
        self.proof.write_text(json.dumps(self.report.return_value))
        self.enterContext(patch.object(pilot.plan, 'LAUNCH', self.key))
        self.enterContext(patch.object(pilot, 'ATTEMPT', self.after.name))
        self.enterContext(patch.object(pilot, 'SELECTION', s.d.digest(self.after/'selection.json')))
        self.enterContext(patch.object(pilot, 'contract', return_value=(self.proof, self.report)))
        self.enterContext(patch.object(s.follow, 'staging_bases', return_value=self.bases))
        self.enterContext(patch.object(s.follow, 'pin_sequence', return_value=token['campaign']))
        self.store = prior.store
        self.store.run = s.space.UNROLL
        self.preview = dict(prior.preview, launch=launch, token='b'*64)
        self.retire = self.enterContext(patch.object(s.retire_rounds, 'retire', side_effect=self.dispatch))

    def prepare(self):
        p = self.prior
        s.prepare(p.ssh, self.folder, self.key, self.after, p.receipt, p.lease,
                  p.devices, None, Mock(), p.budget)

    dispatch = s._bind(test_unroll_space.UnrollSpace.dispatch, s=s)
    test_never_repeat_interrupted_commit = test_unroll_space.UnrollSpace.test_never_repeat_interrupted_commit

    def test_reattach_and_recheck_all_predecessor_inputs(self):
        self.prepare()
        self.report.assert_called_once_with(self.after)
        row = s._read(self.output)
        self.assertEqual((row['launch'], row['bytes']), (self.key, self.preview['total_bytes']))
        for root, _ in self.bases:
            self.assertEqual(row['files'][str(root/'inputs.tar.gz')], s.d.digest(root/'inputs.tar.gz'))
        (self.folder/'staging.json').write_text('{}')
        self.prepare()
        (self.folder.parent/'inputs.tar.gz').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'retirement receipts'):
            self.prepare()
        self.assertEqual(self.retire.call_count, 2)

    def test_require_strict_negative_and_exact_staging_bases(self):
        self.assertEqual([p.name for p, _ in self.bases], [s.space.UNROLL, s.space.SEQUENCE,
                                                          s.space.ASCENT, s.space.STITCH])
        for bases in (self.bases[:-1], self.bases[::-1], [*self.bases[:-1], (self.bases[-1][0], self.key)]):
            with patch.object(s.follow, 'staging_bases', return_value=bases), \
                    self.assertRaisesRegex(RuntimeError, 'staging bases'):
                self.prepare()
        self.report.return_value = dict(replication=dict(passes=True))
        with self.assertRaises(ValueError):
            self.prepare()
        for verdict in (True, None, 0):
            self.report.return_value = dict(replication=dict(passes=verdict))
            self.proof.write_text(json.dumps(self.report.return_value))
            with self.assertRaises(ValueError):
                self.prepare()
        self.retire.assert_not_called()

    def test_reject_changed_or_interrupted_earlier_retirement(self):
        self.prior.inputs.write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'Changed Sequence retirement'):
            self.prepare()
        self.prior.inputs.write_text(self.prior.inputs.name)
        self.prior.output.unlink()
        with self.assertRaisesRegex(RuntimeError, 'incomplete Sequence'):
            self.prepare()
        self.retire.assert_not_called()

    def test_recheck_stitch_before_commit(self):
        def change(*args, **kwargs):
            if kwargs.get('commit'):
                (self.bases[-1][0]/'inputs.tar.gz').write_bytes(b'changed size')
            return self.dispatch(*args, **kwargs)

        self.retire.side_effect = change
        with self.assertRaisesRegex(RuntimeError, 'Unroll handoff'):
            self.prepare()
        self.assertFalse(self.intent.exists())

    def test_wrong_worker_route_or_missing_supervision_refuses_dispatch(self):
        with patch.object(s.cloud_queue, 'span_job', side_effect=(True, False)), \
                self.assertRaisesRegex(RuntimeError, 'both Summit workers'):
            self.prepare()
        with patch.object(s.d.v, 'watching', return_value=False), \
                self.assertRaisesRegex(RuntimeError, 'Unroll handoff'):
            self.prepare()
        self.retire.assert_not_called()

    def test_insufficient_space_never_commits(self):
        self.prior.free.return_value = str(9_000_000_000 - self.preview['total_bytes'] - 1)
        with self.assertRaisesRegex(ValueError, 'Insufficient eligible'):
            self.prepare()
        self.retire.assert_called_once()
        self.assertFalse(self.intent.exists())


if __name__ == '__main__':
    unittest.main()
