"""A training handoff can retire only the verified benchmark lane copies."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import range_space as space


class Reclaim(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.devices = [1, 2]
        self.lease = dict(id=3, gpu='test')
        previous = None
        for module, name in ((space.union, 'union'), (space.encoder, 'encoder'), (space.range_plan, 'range')):
            target = root/name
            self.enterContext(patch.object(module, 'TARGET', target))
            folder = target/('attempt-'+name)
            folder.mkdir(parents=True)
            record = dict(attempt=folder.name, plan=module.LAUNCH)
            if previous:
                (folder/'selection.json').write_text(json.dumps(dict(after=previous)))
            previous = record
            if name != 'range':
                report = dict(pins=dict(launch=module.LAUNCH), devices=self.devices,
                              archives={job['name']: 'hash' for job in module.jobs()[0]})
                (folder/(name+'.verified.json')).write_text(json.dumps(report))
                (folder/'deployed.json').write_text(json.dumps(dict(
                    key=module.LAUNCH, devices=self.devices, attempt=folder.name)))
        self.folder, self.after = folder, space.encoder.TARGET/'attempt-encoder'
        def prior(folder, receipt, instance, past):
            study = space.encoder if past == self.after else space.union
            return dict(attempt=past.name, plan=study.LAUNCH)
        self.enterContext(patch.object(space.follow, 'predecessor', prior))
        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['unused'], devices=lambda *_: self.devices,
                                         archives=lambda *_: dict(scratch=object())))
        self.enterContext(patch.object(space.d.v, 'watching', return_value=True))
        self.retire = self.enterContext(patch.object(space.retire_sequence, 'closed_inputs'))

    def release(self):
        space.release(None, self.folder, space.range_plan.LAUNCH, self.after, None,
                      self.lease, self.devices, None, lambda: None, MagicMock())

    def test_both_jobs_use_exact_preview_and_preserve_shared_bases(self):
        preview = dict(total_bytes=123, slots={'0': {}, '1': {}}, seed=False)
        self.retire.side_effect = [preview, dict(preview, committed=True), dict(preview, total_bytes=0)]
        self.release()
        calls = self.retire.call_args_list
        self.assertEqual([c.args[2] for c in calls], [space.encoder.LAUNCH]*2+[space.union.LAUNCH])
        self.assertTrue(all(c.kwargs['seed'] is False for c in calls))
        self.assertEqual([c.kwargs['preview'] for c in calls], [None, preview, None])

    def test_wrong_gpu_in_the_older_receipt_stops_both_previews(self):
        path = space.union.TARGET/'attempt-union'/'deployed.json'
        path.write_text(json.dumps(dict(json.loads(path.read_bytes()), devices=[2, 1])))
        with self.assertRaisesRegex(RuntimeError, 'evidence'):
            self.release()
        self.retire.assert_not_called()

    def test_a_staged_workspace_or_base_in_preview_blocks_cleanup(self):
        self.retire.return_value = dict(total_bytes=1, slots={'0': {}, '1': {}, 'inputs': {}}, seed=True)
        with self.assertRaisesRegex(RuntimeError, 'lane inputs'):
            self.release()
        (self.folder/'staging.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'staging'):
            self.retire.call_args.kwargs['guard']()
        self.retire.assert_called_once()
