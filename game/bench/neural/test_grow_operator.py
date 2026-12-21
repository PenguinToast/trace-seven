"""Check E1201 training, handoff, evaluator and snapshot identities independently."""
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
import sustain_plan
import cloud_queue as cloud
import curve_results
import dual_queue
import paired_transcripts
import circuit_delta
import circuit_panels as panels
import grow_follow
import stream_follow
import grow_plan as plan
import grow_results as reader
import grow_window
import terminal_pair
from test_credit_route import package


class GrowOperator(unittest.TestCase):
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
        self.assertEqual(plan.parents.LAUNCH, sustain_plan.LAUNCH)
        launch, base, paths = circuit_delta._route(False, False, 'grow')
        self.assertEqual((launch, base), (sustain_plan.LAUNCH, plan.parents.INPUTS))
        self.assertEqual(set(paths), {p for _, _, p in plan.paths()})
        for name, lane, path in plan.paths():
            self.assertTrue(paths[path].endswith(f"/sustain-{name[-1]}/{lane}/0239.pt"))
        for job in jobs:
            self.assertIs(cloud.window_validator(job), grow_window)
            self.assertIn(cloud.digest(Path(grow_window.__file__)), cloud.window_loader(job))
        with patch.object(plan, 'PLAN', 'e'*64), self.assertRaisesRegex(RuntimeError, 'sealed grow'):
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
            for changed in (replace(job, key=sustain_plan.LAUNCH), replace(job, spec=dict(spec, args=[]))):
                with self.assertRaises(ValueError):
                    uploads.freeze_bound(changed)

    def test_no_shared_deals_or_changed_predecessor(self):
        field = panels.study(grow=True)
        old = panels.study(sustain=True)
        self.assertNotEqual(field.root, old.root)
        self.assertEqual(field.receipt, 'grow.verified.json')
        self.assertEqual(field.source, old.source)
        self.assertTrue(field.rule.SEEDS.keys().isdisjoint(old.rule.SEEDS))
        with self.assertRaises(ValueError):
            panels.study(grow=True, sustain=True)
        after = grow_follow.prior.plan.TARGET.absolute()/grow_follow.ATTEMPT
        after.mkdir(parents=True)
        receipt = Path.cwd()/'receipt'
        receipt.write_text('{}')
        prior = dict(sha256=grow_follow.SELECTION, plan=grow_follow.prior.plan.LAUNCH)
        with patch.object(stream_follow, 'predecessor', return_value=prior), patch.object(stream_follow, 'check_bases'):
            args = self.root/'attempt', receipt, grow_follow.space.shared_failed.INSTANCE, after
            self.assertEqual(grow_follow.contract(*args)[0], after/'response.verified.json')
            prior['sha256'] = 'a'*64
            with self.assertRaisesRegex(ValueError, 'assignment'):
                grow_follow.contract(*args)
