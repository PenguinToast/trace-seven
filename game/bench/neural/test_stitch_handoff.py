"""E1259. Check the staged pair, handoff evidence and restore limits without a rental."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import cloud_queue
import curve_results
import dual_queue
import reach_results
import retire_rounds
import stitch_follow as handoff
import stitch_plan as plan
import stitch_results
import stream_follow
import stream_space
from test_credit_route import package


class StitchHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        self.folder = self.root/('attempt-'+'2'*32)
        package(self.root, plan.jobs(), library='.neural/libcompleted_stream.so')
        self.enterContext(patch.multiple(plan, LAUNCH=dual_queue.plan(self.root)[1],
                                        PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_pins_workers_readers_and_dual_assignment(self):
        jobs, files = stream_follow.pinned(self.root, plan.LAUNCH)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        self.assertIs(retire_rounds.window_reader(self.root.name), stitch_results)
        self.assertEqual(curve_results.study_for(self.root).launch, plan.LAUNCH)
        with self.assertRaises(ValueError):
            dual_queue.partition(jobs, [[j['name']] for j in reversed(jobs)])
        for spec in jobs:
            self.assertEqual(cloud_queue.window_harness(spec), 'queue_stitch.py')
            self.assertFalse(cloud_queue.span_job(spec))
            args = spec['args']
            with self.assertRaises(ValueError):
                cloud_queue.harness_for(dict(spec, args=['240' if k == '40' else k for k in args]))

    def test_snapshot_limits_and_terminal_evidence(self):
        self.assertEqual(stream_space.LIVE_BYTES + stream_space.upload_limit(self.root.name), 9_000_000_000)
        for i,spec in enumerate(plan.jobs()):
            name = spec['name']
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=self.root.name)
            job = async_cloud.Job(plan.LAUNCH, i, i, spec, self.folder, SimpleNamespace(scope=scope))
            self.assertEqual(async_cloud.freeze_bound(job), 512 << 20)
            item = async_cloud.Item(job.key, name, 1, i, async_cloud.filename(name, 1), 512 << 20,
                                    'a'*64, True, dict(attempt=self.folder.name, count=80, md5='c'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=item.size+1))
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=reach_results.plan.LAUNCH))
        self.folder.mkdir()
        with patch.object(stitch_results, 'report', return_value=dict(games=69120)):
            self.assertEqual(stream_follow.terminal_reporter(self.folder)(), dict(games=69120))
        self.assertEqual(json.loads((self.folder/'stitch.verified.json').read_bytes()), dict(games=69120))

    def test_no_claim_before_reach_proof_and_admission(self):
        after = reach_results.plan.TARGET.absolute()/handoff.ATTEMPT
        after.mkdir(parents=True)
        receipt = self.root/'lease.json'
        receipt.write_text('{}')
        pinned = dict(sha256=handoff.SELECTION, plan=reach_results.plan.LAUNCH)
        self.enterContext(patch.object(stream_follow, 'predecessor', return_value=pinned))
        self.enterContext(patch.object(stream_follow, 'check_bases'))
        self.enterContext(patch.object(handoff, 'inputs'))
        self.enterContext(patch.object(handoff.prior, 'safe'))
        self.enterContext(patch.object(reach_results, 'report', return_value=dict(games=414720)))
        admit = self.enterContext(patch.object(handoff.peer, 'admit', return_value=False))
        args = self.folder, receipt, plan.LAUNCH, stream_space.shared_failed.INSTANCE, after
        proof = after/'reach.verified.json'
        proof.write_text('{"games":1}')
        with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
            handoff.gate(*args)
        admit.assert_not_called()
        proof.write_text('{"games":414720}')
        with self.assertRaisesRegex(ValueError, 'admission'):
            handoff.gate(*args)
        admit.assert_called_once_with('stitch', receipt, {})
        admit.return_value = True
        handoff.gate(*args)
        pinned['sha256'] = 'a'*64
        with self.assertRaisesRegex(ValueError, 'assignment'):
            handoff.gate(*args)


if __name__ == '__main__':
    unittest.main()
