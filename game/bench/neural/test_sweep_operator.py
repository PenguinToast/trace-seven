"""Check E1100 training, handoff, evaluator and snapshot identities independently."""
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
import cache_plan
import circuit_panels as panels
import cloud_queue as cloud
import curve_results
import dual_queue
import paired_transcripts
import peer_follow
import placement_plan
import stream_follow
import sweep_plan as plan
import sweep_results as reader
import sweep_window
import terminal_pair
from test_credit_route import package


class SweepOperator(unittest.TestCase):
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
        self.assertEqual(peer_follow.predecessor('sweep'),
                         (placement_plan.TARGET, placement_plan.LAUNCH, 'placement.verified.json'))
        self.assertEqual(plan.parents.LAUNCH, cache_plan.LAUNCH)
        for job in jobs:
            self.assertIs(cloud.window_validator(job), sweep_window)
            self.assertIn(cloud.digest(Path(sweep_window.__file__)), cloud.window_loader(job))
        with patch.object(plan, 'PLAN', 'e'*64), self.assertRaisesRegex(RuntimeError, 'sealed sweep'):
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
            for changed in (replace(job, key=placement_plan.LAUNCH), replace(job, spec=dict(spec, args=[]))):
                with self.assertRaises(ValueError):
                    uploads.freeze_bound(changed)

    def test_fresh_openings_and_no_cross_field_cache_collisions(self):
        field = panels.study(sweep=True)
        self.assertEqual((field.plan, field.results, field.receipt), (plan, reader, 'sweep.verified.json'))
        self.assertEqual(field.root, Path('.neural/sweep-field-e1100'))
        with self.assertRaises(ValueError):
            panels.study(sweep=True, cache=True)
        for name in plan.SEEDS:
            parent = field.root/name
            cmd = panels.command(parent/'lane0-0', Path('player.pt'), name, parent/'controls', field=field)
            self.assertEqual(cmd[cmd.index('--deals')+1], name+'-dev')
            self.assertEqual(cmd[cmd.index('--control-cache')+1], str((parent/'controls').resolve()))
            self.assertEqual(cmd[cmd.index('--games')+1], '144')
