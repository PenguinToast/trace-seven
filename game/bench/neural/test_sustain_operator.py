"""Check E1148 training, handoff, evaluator and snapshot identities independently."""
from contextlib import chdir
from dataclasses import replace
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as uploads
import sweep_plan
import cloud_queue as cloud
import curve_results
import dual_queue
import paired_transcripts
import peer_follow
import age_plan
import stream_follow
import sustain_plan as plan
import sustain_results as reader
import sustain_window
import terminal_pair
from test_credit_route import package


class SustainOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        package(self.root, plan.jobs())
        self.enterContext(patch.multiple(plan, LAUNCH=dual_queue.plan(self.root)[1],
                                         PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_selected_run_binds_workers_and_both_receipt_readers(self):
        jobs, files = stream_follow.pinned(self.root, plan.LAUNCH)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        self.assertIs(paired_transcripts.study(self.root.name), reader)
        self.assertIs(terminal_pair._reader(self.root/'attempt'), reader)
        self.assertEqual(curve_results.study_for(self.root).launch, plan.LAUNCH)
        self.assertEqual(peer_follow.predecessor('sustain'),
                         (age_plan.TARGET, age_plan.LAUNCH, 'age.verified.json'))
        self.assertEqual(plan.parents.LAUNCH, sweep_plan.LAUNCH)
        for job in jobs:
            self.assertIs(cloud.window_validator(job), sustain_window)
            self.assertIn(cloud.digest(Path(sustain_window.__file__)), cloud.window_loader(job))
        with patch.object(plan, 'PLAN', 'e'*64), self.assertRaisesRegex(RuntimeError, 'sealed sustain'):
            stream_follow.pinned(self.root, plan.LAUNCH)

    def test_snapshot_boundary_is_specific_to_authorized_workers(self):
        size = 768 << 20
        folder = self.root/('attempt-'+'2'*32)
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
            for changed in (replace(job, key=age_plan.LAUNCH), replace(job, spec=dict(spec, args=[]))):
                with self.assertRaises(ValueError):
                    uploads.freeze_bound(changed)
