"""E1276. Bind Sequence to the retained worker and all four staging bases."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sequence_space as s


class SequenceSpace(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = s.pilot.plan.TARGET.absolute()/('attempt-'+'b'*32)
        self.after = s.source.TARGET.absolute()/s.pilot.ATTEMPT
        self.receipt = Path('.neural/lease.json').absolute()
        self.devices = ['left', 'right']
        self.lease = dict(id=s.space.shared_failed.INSTANCE, gpus=2, gpu='fixture')
        self.key = 'a'*64
        self.enterContext(patch.object(s.pilot.plan, 'LAUNCH', self.key))
        for folder in (self.folder, self.after):
            folder.mkdir(parents=True)
            (folder/'claimed.json').write_bytes(b'original claim')
            (folder/'selection.json').write_bytes(folder.name.encode())
        claim = s.d.digest(self.folder/'claimed.json')
        self.enterContext(patch.dict(s.space.shared_failed.PINS, {'claimed.json': claim}))
        self.enterContext(patch.object(s.pilot, 'SELECTION', s.d.digest(self.after/'selection.json')))
        token = dict(lease=self.lease, claimed=str(self.folder/'claimed.json'), sha256=claim,
                     campaign=s.d.digest(self.folder/'selection.json'), host='original')
        self.receipt.with_suffix('.stream').write_text(json.dumps(token))
        (self.after/'deployed.json').write_text(json.dumps(
            dict(key=s.source.LAUNCH, devices=self.devices, attempt=self.after.name)))
        proof = dict(games=414720)
        (self.after/'ascent.verified.json').write_text(json.dumps(proof))
        self.report = self.enterContext(patch.object(s.ascent_results, 'report', return_value=proof))
        self.bases = [(p.TARGET.absolute(), p.LAUNCH) for p in s.BASES]
        self.enterContext(patch.object(s.follow, 'staging_bases', return_value=self.bases))
        self.ssh, self.guard, self.budget = Mock(), Mock(), Mock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'original'
        self.live = self.enterContext(patch.object(s.d, 'devices', return_value=self.devices))
        self.enterContext(patch.object(s.d.v, 'watching', return_value=True))
        self.enterContext(patch.object(s.d, 'credentials', side_effect=AssertionError('unexpected storage access')))
        self.run = self.enterContext(patch.object(s.d, 'execute', return_value='9000000000'))

    def prepare(self):
        s.prepare(self.ssh, self.folder, self.key, self.after, self.receipt, self.lease,
                  self.devices, None, self.guard, self.budget)

    def test_fresh_and_reattached_preserve_evidence(self):
        def contents():
            return {p: p.read_bytes() for p in Path('.neural').rglob('*') if p.is_file()}

        for name in (None, 'staging.json', 'deployed.json'):
            if name:
                (self.folder/name).write_text(json.dumps(
                    dict(key=self.key, devices=self.devices, attempt=self.folder.name)))
            before = contents()
            self.prepare()
            self.assertEqual(contents(), before)
        self.assertEqual(self.report.call_count, 3)
        self.report.assert_called_with(self.after)
        self.budget.reserve.assert_not_called()

    def test_shortfall_requires_verified_archives_and_no_second_cleanup(self):
        from types import SimpleNamespace
        self.run.return_value = '8500000000'
        self.enterContext(patch.object(s.follow, 'unstarted'))
        self.enterContext(patch.object(s.follow, 'pin_sequence', return_value=s.d.digest(self.folder/'selection.json')))
        self.enterContext(patch.object(s.owner, '_owner'))
        self.enterContext(patch.object(s.d, 'credentials', return_value=['fixture']))
        store = SimpleNamespace(bucket=s.closed.BUCKET, lane='scratch', run=s.space.ASCENT)
        self.enterContext(patch.object(s.d, 'archives', return_value={'scratch': store}))
        slots = {str(i): dict(files=144, bytes=50000000, missing=0) for i in (0, 1)}
        part = dict(launch=s.source.LAUNCH, seed=False, committed=False, token='e'*64,
                    slots=slots, total_bytes=100000000)
        evidence = {k: s.d.digest(self.after/k) for k in ('ascent.verified.json', 'selection.json', 'deployed.json')}
        preview = dict(launch=s.source.LAUNCH, committed=False, proof=evidence, batches=[part]*10,
                       files=2880, total_bytes=1000000000)
        retire = self.enterContext(patch.object(s.retire_tapes, 'retire',
                                   side_effect=[preview, dict(preview, committed=True)]))
        self.prepare()
        self.assertEqual(retire.call_args.kwargs['preview'], preview)
        self.prepare()
        self.assertEqual(retire.call_count, 2)
        (self.folder/'ascent-tapes.done.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'receipt'):
            self.prepare()
        self.assertEqual(retire.call_count, 2)
        with self.assertRaisesRegex(RuntimeError, 'tape totals'):
            s.validate(dict(preview, files=2879), evidence)

    def test_preserve_four_bases_in_order_and_with_original_launch(self):
        bases = self.bases
        self.assertEqual([p.name for p, _ in bases], ['cloud-ascent-e1268', 'cloud-stitch-e1259',
                                                     'cloud-reach-e1239', 'cloud-mixed-e1205'])
        for changed in (bases[:-1], bases[::-1], [*bases[:2], (bases[2][0], bases[1][1]), bases[3]]):
            with patch.object(s.follow, 'staging_bases', return_value=changed):
                with self.assertRaisesRegex(RuntimeError, 'staging bases'):
                    self.prepare()

    def test_reject_changed_predecessor_or_claim(self):
        for path in (self.after/'selection.json', self.after/'claimed.json', self.after/'deployed.json',
                     self.folder/'selection.json', self.folder/'claimed.json'):
            original = path.read_bytes()
            path.write_text('{}')
            with self.assertRaisesRegex(RuntimeError, 'claim or Ascent deployment'):
                self.prepare()
            path.write_bytes(original)
        self.report.assert_not_called()
        self.report.return_value = dict(games=0)
        with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
            self.prepare()

    def test_reject_different_devices_or_reduced_reservation(self):
        self.live.return_value = self.devices[::-1]
        with self.assertRaisesRegex(RuntimeError, 'worker or supervision'):
            self.prepare()
        self.live.return_value = self.devices
        for change in (patch.object(s.space, 'LIVE_BYTES', 6_999_999_999),
                       patch.object(s.space, 'upload_limit', return_value=1_999_999_999)):
            with change, self.assertRaisesRegex(RuntimeError, 'reserve'):
                self.prepare()


if __name__ == '__main__':
    unittest.main()
