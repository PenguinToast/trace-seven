"""E1278. Exercise the real two-pass handoff with no worker or storage access."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_ascent_space
import unroll_follow as pilot
import unroll_space as s


class UnrollSpace(unittest.TestCase):
    # Recompute the physical allowlist against E1276's actual protocol and jobs.
    test_retention = s._bind(test_ascent_space.AscentSpace.test_active_window_protocol_and_all_retained_checkpoints,
                             a=s)

    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.key = 'a'*64
        self.folder = pilot.plan.TARGET.absolute()/('attempt-'+'b'*32)
        self.after = s.source.TARGET.absolute()/pilot.ATTEMPT
        self.receipt = Path('.neural/lease.json').absolute()
        self.devices = ['left', 'right']
        self.lease = dict(id=s.space.shared_failed.INSTANCE, gpus=2, gpu='fixture')
        self.proof = self.after/'sequence.verified.json'
        self.intent = self.after/'retire-window.intent.json'
        self.output = self.folder/'retired-sequence.json'
        self.inputs = self.after.parent/'inputs.tar.gz'
        self.bases = [(p.TARGET.absolute(), p.LAUNCH) for p in s.BASES]
        packages = (root/name for root, _ in [(self.folder.parent, self.key), *self.bases]
                    for name in ('inputs.tar.gz', 'jobs.json', 'lanes.json', 'files.json', 'origins.json'))
        for path in (self.folder/'selection.json', self.folder/'claimed.json', self.after/'load.jsonl',
                     *packages, *s.records(s.source, self.after)):
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_text(path.name)
        claim = s.d.digest(self.folder/'claimed.json')
        token = dict(lease=self.lease, claimed=str(self.folder/'claimed.json'), sha256=claim,
                     campaign=s.d.digest(self.folder/'selection.json'), host='original')
        self.receipt.with_suffix('.stream').write_text(json.dumps(token))
        (self.after/'deployed.json').write_text(json.dumps(
            dict(key=s.source.LAUNCH, devices=self.devices, attempt=self.after.name)))
        self.report = Mock(return_value=dict(replication=dict(passes=False)))
        self.proof.write_text(json.dumps(self.report.return_value))
        self.enterContext(patch.dict(s.space.shared_failed.PINS, {'claimed.json': claim}))
        self.enterContext(patch.object(pilot.plan, 'LAUNCH', self.key))
        self.enterContext(patch.object(pilot, 'SELECTION', s.d.digest(self.after/'selection.json')))
        self.enterContext(patch.object(pilot, 'contract', return_value=(self.proof, self.report)))
        self.ssh, self.budget = Mock(), Mock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'original'
        self.enterContext(patch.object(s.follow, 'staging_bases', return_value=self.bases))
        self.enterContext(patch.object(s.follow, 'unstarted'))
        self.enterContext(patch.object(s.follow, 'pin_sequence', return_value=token['campaign']))
        self.enterContext(patch.object(s.owner, '_owner'))
        self.enterContext(patch.object(s.d, 'devices', return_value=self.devices))
        self.enterContext(patch.object(s.d.v, 'watching', return_value=True))
        self.enterContext(patch.object(s.d, 'credentials', return_value=['fixture']))
        self.free = self.enterContext(patch.object(s.d, 'execute', return_value='5000000000'))
        self.store = SimpleNamespace(bucket=s.closed.BUCKET, lane='scratch', run=s.space.SEQUENCE)
        self.enterContext(patch.object(s.d, 'archives', return_value={'scratch': self.store}))
        self.preview = dict(launch=s.source.LAUNCH, committed=False, seed=False, token='a'*64,
                            slots={k: dict(files=74, bytes=2_315_839_472, missing=0) for k in ('0', '1')},
                            total_bytes=4_631_678_944)
        self.retire = self.enterContext(patch.object(s.retire_rounds, 'retire', side_effect=self.dispatch))

    def prepare(self):
        s.prepare(self.ssh, self.folder, self.key, self.after, self.receipt, self.lease,
                  self.devices, None, Mock(), self.budget)

    def dispatch(self, ssh, after, spec, store, *, commit=None):
        self.assertEqual((after, spec.launch, store), (self.after, s.source.LAUNCH, self.store))
        ssh.get_transport()  # Real dispatch guard and exclusive intent creation.
        if commit is None:
            return self.preview
        self.assertEqual(commit, self.preview['token'])
        self.assertEqual(s._read(self.intent), self.preview)
        return dict(self.preview, committed=True)

    def test_exact_commit_reattachment_and_changed_input(self):
        self.prepare()
        self.report.assert_called_once_with(self.after)
        self.assertEqual(s._read(self.output)['bytes'], self.preview['total_bytes'])
        (self.folder/'staging.json').write_text('{}')
        self.prepare()
        self.inputs.write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'retirement receipts'):
            self.prepare()
        self.assertEqual(self.retire.call_count, 2)

    def test_changed_inputs_between_readback_and_commit(self):
        def change(*args, **kwargs):
            if kwargs.get('commit'):
                (self.bases[-1][0]/'inputs.tar.gz').write_bytes(b'changed size')
            return self.dispatch(*args, **kwargs)

        self.retire.side_effect = change
        with self.assertRaisesRegex(RuntimeError, 'Sequence handoff'):
            self.prepare()
        self.assertFalse(self.intent.exists())

    def test_never_repeat_interrupted_commit(self):
        def interrupt(*args, **kwargs):
            result = self.dispatch(*args, **kwargs)
            if kwargs.get('commit'):
                raise ConnectionError
            return result

        self.retire.side_effect = interrupt
        with self.assertRaises(ConnectionError):
            self.prepare()
        self.assertTrue(self.intent.exists())
        self.assertFalse(self.output.exists())
        with self.assertRaisesRegex(RuntimeError, 'Inspect incomplete'):
            self.prepare()
        self.assertEqual(self.retire.call_count, 2)

    def test_negative_screen_and_exact_staging_bases_required(self):
        self.assertEqual([p.name for p, _ in self.bases], [s.space.SEQUENCE, s.space.ASCENT,
                                                          s.space.STITCH, s.space.REACH])
        for bases in (self.bases[:-1], self.bases[::-1], [*self.bases[:-1], (self.bases[-1][0], self.key)]):
            with patch.object(s.follow, 'staging_bases', return_value=bases), \
                    self.assertRaisesRegex(RuntimeError, 'staging bases'):
                self.prepare()
        self.report.return_value = dict(replication=dict(passes=True))
        with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
            self.prepare()
        self.proof.write_text(json.dumps(self.report.return_value))
        with self.assertRaisesRegex(ValueError, 'Replicate Sequence'):
            self.prepare()
        self.retire.assert_not_called()

    def test_staging_or_interrupted_prior_cleanup_refuses_first_dispatch(self):
        (self.folder/'staging.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Inspect incomplete'):
            self.prepare()
        (self.after/'ascent-tapes.preview.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Inspect interrupted Ascent'):
            self.prepare()
        self.retire.assert_not_called()

    def test_preserve_reserve_even_if_eligible_bytes_fall_one_short(self):
        self.free.return_value = str(9_000_000_000 - self.preview['total_bytes'] - 1)
        with self.assertRaisesRegex(ValueError, 'Insufficient eligible'):
            self.prepare()
        self.retire.assert_called_once()
        self.assertFalse(self.intent.exists())


if __name__ == '__main__':
    unittest.main()
