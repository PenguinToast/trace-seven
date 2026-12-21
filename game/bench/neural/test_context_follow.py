"""Keep E1047's matched labels, receipts and upload bounds separate from E1027."""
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
import cache_plan as prior
import cache_results
import context_plan as plan
import context_results
import context_rule as rule
import context_schedule as field
import peer_follow as peer
import stream_follow as follow


class ContextFollow(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.after = prior.TARGET.absolute()/('attempt-'+'a'*32)
        self.folder = plan.TARGET.absolute()/('attempt-'+'b'*32)
        self.after.mkdir(parents=True)
        self.folder.mkdir(parents=True)

    def test_only_e1027_can_return_the_lease_and_context_writes_its_own_proof(self):
        project, key, report = peer.predecessor('context')
        self.assertEqual((project, key, report), (prior.TARGET, prior.LAUNCH, 'cache.verified.json'))
        self.assertFalse(peer.signed_off('context', self.after, report))
        finished = dict(games=414720, terminal=True)
        path = self.after/report
        with patch.object(cache_results, 'report', return_value=finished):
            path.write_text(json.dumps(dict(finished, terminal=False)))
            with self.assertRaisesRegex(RuntimeError, 'predecessor proof'):
                peer.signed_off('context', self.after, report)
            path.write_text(json.dumps(finished))
            self.assertTrue(peer.signed_off('context', self.after, report))
        with patch.object(plan, 'read_plan', return_value=({}, [], {})):
            with self.assertRaisesRegex(RuntimeError, 'sealed context'):
                follow.pinned(self.folder.parent, plan.LAUNCH)
        with patch.object(context_results, 'report', return_value={'games': 69120}):
            publish = follow.terminal_reporter(self.folder)
        with patch.object(context_results, 'report', side_effect=AssertionError('reloaded reader')):
            self.assertEqual(publish(), {'games': 69120})
        self.assertEqual(json.loads((self.folder/'context.verified.json').read_bytes()), {'games': 69120})

    def test_each_arm_must_use_the_exact_distinct_matched_schedule(self):
        for small, pins in [(False, field.WORKLOADS), (True, field.SMOKE)]:
            for job in field.SEEDS:
                a, b = (pins[f'{job}-{i}'].encode() for i in range(2))
                with patch.object(rule, 'digest', bytes.decode):
                    rule.check_workloads(job, 'lane0', a, b, small)
                    rule.check_workloads(job, 'lane1', b, a, small)
                    for first, second in [(a, a), (b, a), (b, b), (a, b'other')]:
                        with self.assertRaisesRegex(ValueError, 'Wrong context workloads'):
                            rule.check_workloads(job, 'lane0', first, second, small)
                    with self.assertRaises(ValueError):
                        rule.check_workloads(job, 'lane0', a, b, not small)

    def test_backup_bounds_and_handoff_identity(self):
        for slot, spec in enumerate(plan.jobs()):
            scope = dict(job=spec['name'], plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = async_cloud.Job(plan.LAUNCH, slot, slot, spec, self.folder, SimpleNamespace(scope=scope))
            bound = async_cloud.freeze_bound(job)
            self.assertEqual(bound, 512 << 20)
            item = async_cloud.Item(job.key, job.name, 1, slot, async_cloud.filename(job.name, 1),
                                    bound, 'f'*64, True, dict(attempt=self.folder.name, count=80, md5='a'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=bound+1))
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=prior.LAUNCH))
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, spec=dict(spec, args=plan.jobs()[1-slot]['args'])))


if __name__ == '__main__':
    unittest.main()
