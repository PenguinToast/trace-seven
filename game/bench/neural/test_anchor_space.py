"""E1010. Check the historical fork's disk, publication and handoff boundaries offline."""
from contextlib import chdir
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_plan as plan
import async_cloud as cloud
import credit_live_plan as prior
import credit_results
import stream_space as space


class AnchorSpace(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.multiple(plan, PLAN='1'*64, LAUNCH='2'*64))
        self.folder = plan.TARGET.absolute()/('attempt-'+'b'*32)
        self.folder.mkdir(parents=True)

    def test_size_limit_binds_both_exact_jobs_including_recovered_uploads(self):
        bound = 512 << 20
        jobs = plan.jobs()
        for i, spec in enumerate(jobs):
            name = spec['name']
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = cloud.Job(plan.LAUNCH, i, i, spec, self.folder, SimpleNamespace(scope=scope))
            self.assertEqual(cloud.freeze_bound(job), bound)
            item = cloud.Item(job.key, name, 1, i, cloud.filename(name, 1), bound, 'f'*64, True,
                              dict(attempt=self.folder.name, count=80, md5='a'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=bound+1))
            with patch.object(plan, 'PLAN', None), self.assertRaises(ValueError):
                cloud.freeze_bound(job)
            for changed in (replace(job, key=prior.LAUNCH), replace(job, spec=dict(spec, args=[])),
                            replace(job, spec=dict(spec, args=jobs[1-i]['args']))):
                with self.assertRaises(ValueError):
                    cloud.freeze_bound(changed)
            # Check the remote preflight before either the lock or a file write.
            for limit, error in ((bound, 'Unrecognized deployment'), (4 << 30, 'Invalid staging limit')):
                argv = ['-c', str(i), name, '1', 'candidate', 'partial', '0', 'wrong', 'wrong', str(limit)]
                with (patch.dict(sys.modules, fcntl=Mock()), patch.object(sys, 'argv', argv),
                      patch.object(Path, 'read_bytes', return_value=b'wrong deployment'),
                      self.assertRaisesRegex(ValueError, error)):
                    exec(cloud._FREEZE, {'Path': Path})

    def test_space_gate_requires_both_reserves_before_staging(self):
        uploads = space.upload_limit(plan.TARGET.name)
        minimum = space.LIVE_BYTES+uploads
        self.assertEqual((uploads, minimum), (2_000_000_000, 9_000_000_000))
        schedule = SimpleNamespace(queue=Mock(pending_bytes=0))
        with patch.object(space.d, 'execute', return_value=str(minimum-1)), self.assertRaisesRegex(
                RuntimeError, 'Insufficient space'):
            space.follow.wait_for_space(None, lambda: None, schedule, minimum=minimum)
        with patch.object(space.d, 'execute', return_value=str(minimum)):
            space.follow.wait_for_space(None, lambda: None, schedule, minimum=minimum)

    def handoff(self):
        self.after = prior.TARGET.absolute()/space.CREDIT_ATTEMPT
        self.after.mkdir(parents=True)
        self.receipt = self.after/'lease.json'
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2)
        self.receipt.write_text(json.dumps(self.lease))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        selection = self.after/'selection.json'
        selection.write_text(json.dumps(dict(plan=prior.LAUNCH, attempt=self.after.name)))
        self.enterContext(patch.object(space, 'CREDIT_SELECTION', space.d.digest(selection)))
        self.proof = self.after/'credit.verified.json'
        origins = {name: {f'lane{slot}': dict(checkpoint=str(2*i+slot)*64, adam_steps=500000+slot)
                          for slot in (0, 1)} for i, name in enumerate(prior.SEEDS)}
        (self.after.parent/'origins.json').write_bytes(b'origins')
        self.decode = self.enterContext(patch.object(prior.parents, 'decode', return_value=origins))
        self.parents = deepcopy({'anchor-a': origins['credit-a']['lane0'], 'anchor-b': origins['credit-b']['lane1']})
        self.sealed = self.enterContext(patch.object(plan, '_sealed', return_value=(
            None, SimpleNamespace(parents=self.parents), None)))
        self.result = dict(games=414720, devices=[
            dict(job=job, training={lane: dict(parent=p['checkpoint']) for lane, p in pair.items()})
            for job, pair in origins.items()])
        self.proof.write_text(json.dumps(self.result))
        self.report = self.enterContext(patch.object(credit_results, 'report', return_value=self.result))

    def prepare(self):
        space.prepare(None, self.folder, plan.LAUNCH, self.after, self.receipt, self.lease,
                      ['left', 'right'], None, lambda: None, None)

    def test_E991_hands_off_only_the_lease_and_rechecks_both_original_optimizers(self):
        self.handoff()
        with patch.object(space.d, 'credentials', side_effect=AssertionError('unexpected retirement')):
            self.prepare()
            self.decode.assert_called_once_with(b'origins', prior.adapter.PARENTS)
            (self.folder/'deployed.json').touch()
            self.prepare()
        self.assertEqual(self.report.call_count, 2)
        self.assertEqual(list(self.folder.iterdir()), [self.folder/'deployed.json'])
        for name in plan.SEEDS:
            with patch.dict(self.parents[name], adam_steps=500009), self.assertRaisesRegex(RuntimeError, 'E900'):
                self.prepare()
        self.result['devices'][1]['training']['lane1']['parent'] = 'e'*64
        self.proof.write_text(json.dumps(self.result))
        with self.assertRaisesRegex(RuntimeError, 'E991 terminal parent'):
            self.prepare()

    def test_missing_or_changed_predecessor_cannot_stage(self):
        self.handoff()
        self.proof.unlink()
        with self.assertRaises(FileNotFoundError):
            self.prepare()
        self.proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Changed streaming predecessor'):
            self.prepare()
        (self.after/'selection.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.prepare()
        self.sealed.assert_not_called()


if __name__ == '__main__':
    unittest.main()
