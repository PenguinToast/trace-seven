"""E983 consumes the Forecast handoff and the Stride optimizers separately."""
from contextlib import chdir
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forecast_plan
import forecast_results
import peer_follow as peer
import stream_follow as follow
import stream_space as space


class TempoFollow(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.after = forecast_plan.TARGET.absolute()/space.FORECAST_ATTEMPT
        self.folder = Path('.neural', space.TEMPO).absolute()/('attempt-'+'a'*32)
        self.folder.mkdir(parents=True)
        self.after.mkdir(parents=True)
        self.receipt = self.after/'lease.json'
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2, observed=True)
        self.receipt.write_text(json.dumps(self.lease))
        self.receipt.with_suffix('.project').touch()
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        selection = self.after/'selection.json'
        selection.write_text(json.dumps(dict(plan=forecast_plan.LAUNCH, lease=space.shared_failed.LEASE,
                                             project=forecast_plan.TARGET.name, attempt=self.after.name)))
        self.enterContext(patch.object(space, 'FORECAST_SELECTION', space.d.digest(selection)))
        self.proof = self.after/'forecast.verified.json'
        parents = [dict(job='stride-'+arm, checkpoint=arm*64, adam_steps=500_000+i)
                   for i, arm in enumerate('ab')]
        self.result = dict(devices=[dict(detail=dict(parent=p)) for p in parents], games=69_120)
        self.proof.write_text(json.dumps(self.result))
        self.report = self.enterContext(patch.object(forecast_results, 'report', return_value=self.result))
        self.course = SimpleNamespace(parents=deepcopy(dict(zip(('tempo-a', 'tempo-b'), parents))))
        self.target = SimpleNamespace(TARGET=self.folder.parent, PLAN='1'*64, LAUNCH='2'*64,
                                      build=Mock(return_value=dict(launch='2'*64)),
                                      _sealed=Mock(return_value=(None, self.course, None)))
        self.reader = SimpleNamespace(plan=self.target, protocol=lambda: SimpleNamespace(launch=self.target.LAUNCH,
                                                                                       manifest=self.target.PLAN))
        self.enterContext(patch.dict(sys.modules, tempo_plan=self.target, tempo_results=self.reader))

    def prepare(self):
        space.prepare(None, self.folder, self.target.LAUNCH, self.after, self.receipt, self.lease,
                      ['left', 'right'], None, lambda: None, None)

    def test_verified_forecast_handoff_uses_original_optimizers_without_retiring_anything(self):
        self.assertEqual(peer.predecessor('tempo'), (forecast_plan.TARGET, forecast_plan.LAUNCH, self.proof.name))
        self.assertTrue(peer.signed_off('tempo', self.after, self.proof.name))
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(space.TEMPO), 9_000_000_000)
        with patch.object(space.d, 'credentials', side_effect=AssertionError('unexpected retirement')):
            self.prepare()
            (self.folder/'deployed.json').touch()
            self.prepare()
        self.assertEqual(self.target._sealed.call_count, 2)
        self.assertEqual(self.report.call_count, 3)
        self.assertEqual(list(self.folder.iterdir()), [self.folder/'deployed.json'])
        self.course.parents['tempo-a']['adam_steps'] += 1
        with self.assertRaisesRegex(RuntimeError, 'Changed E900'):
            self.prepare()
        self.course.parents['tempo-a'] = self.course.parents['tempo-b']
        with self.assertRaisesRegex(RuntimeError, 'Changed E900'):
            self.prepare()

    def test_invalid_prior_receipt_blocks_handoff_before_staging(self):
        self.proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Changed predecessor proof'):
            peer.signed_off('tempo', self.after, self.proof.name)
        with self.assertRaisesRegex(RuntimeError, 'Changed streaming predecessor'):
            self.prepare()
        (self.after/'selection.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.prepare()
        self.target._sealed.assert_not_called()

    def test_preflight_only_reads_the_separately_prepared_fork(self):
        folder = self.folder.with_name('attempt-'+'c'*32)
        args = 'tempo', folder, self.after, self.receipt, self.lease['id'], Path('unused')
        with self.assertRaisesRegex(RuntimeError, 'fresh continuation'):
            peer.launch(*args, prepare=True)
        with (patch.object(follow, 'pinned'), patch.object(follow.d.v, 'watching', return_value=True),
              patch.object(follow.d.lease, 'available', return_value=True),
              patch.object(peer, 'room', return_value=20_000_000_000),
              patch.object(follow, 'run', side_effect=AssertionError('unexpected launch'))):
            peer.launch(*args)
        self.target.build.assert_called_once_with(check=True)
        self.assertFalse(folder.exists())

    def test_reattachment_checks_manifest_and_publishes_the_bound_reader(self):
        self.target.read_plan = Mock(return_value=(None, None, None))
        self.target.fingerprint = Mock(return_value='0'*64)
        with self.assertRaisesRegex(RuntimeError, 'sealed tempo'):
            follow.pinned(self.folder.parent, self.target.LAUNCH)
        self.reader.report = Mock(return_value={'games': 69_120})
        publish = follow.terminal_reporter(self.folder)
        self.reader.report = Mock(side_effect=AssertionError('changed reader'))
        self.assertEqual(publish(), {'games': 69_120})
        self.assertEqual(json.loads((self.folder/'tempo.verified.json').read_bytes()), {'games': 69_120})


if __name__ == '__main__':
    unittest.main()
