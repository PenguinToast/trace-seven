"""Guard E900 against cross-course staging, misrouted sparse backups and stale receipts."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import cloud_queue as cloud
import curve_results
import dual_queue
import paired_transcripts
import peer_follow
import relay_plan as source
import relay_results
import stride_plan as plan
import stride_results
import stride_window


class Route(unittest.TestCase):
    def test_pair_and_recovery_are_bound_to_course_and_launch(self):
        root = Path(self.enterContext(TemporaryDirectory()))/plan.TARGET.name
        root.mkdir()
        tar = root/'inputs.tar.gz'
        tar.write_bytes(b'fixture')
        a, b = plan.jobs()

        def stage(x, y):
            (root/'lanes.json').write_text(json.dumps([[x['name']], [y['name']]]))
            doc = dict(version=1, image=cloud.IMAGE, inputs=cloud.digest(tar), jobs=[x, y])
            (root/'jobs.json').write_text(json.dumps(doc))
            return dual_queue.plan(root)

        _, launch, files = stage(a, b)
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        for pair in [(a, source.jobs()[1]), (b, a), tuple(source.jobs())]:
            with self.assertRaises(ValueError):
                stage(*pair)
        self.assertIs(cloud.window_validator(a), stride_window)
        self.assertIn(cloud.digest(Path(stride_window.__file__)), cloud.window_loader(b))
        self.assertNotIn('stride_window', cloud.window_loader(source.jobs()[1]))
        self.assertIs(paired_transcripts.study(root.name), stride_results)
        job = SimpleNamespace(spec=a, key=launch, name=a['name'])
        with patch.object(plan, 'LAUNCH', None):
            self.assertEqual(async_cloud.freeze_bound(job), async_cloud.MAX_BYTES)
            with self.assertRaises(ValueError):
                curve_results.study_for(plan.TARGET)
        with patch.object(plan, 'LAUNCH', launch), patch.object(plan, 'PLAN', 'a'*64):
            self.assertEqual(curve_results.study_for(plan.TARGET).launch, launch)
            self.assertEqual(async_cloud.freeze_bound(job), 768 << 20)
            job.spec = b
            self.assertEqual(async_cloud.freeze_bound(job), async_cloud.MAX_BYTES)
            job.spec, job.key = a, source.LAUNCH
            self.assertEqual(async_cloud.freeze_bound(job), async_cloud.MAX_BYTES)

    def test_field_shares_only_the_scorer_and_frozen_weights(self):
        import circuit_panels as panels
        relay, stride = panels.study(relay=True), panels.study(stride=True)
        self.assertEqual(relay.source, stride.source)
        self.assertNotEqual(relay.root, stride.root)
        self.assertEqual(stride.receipt, 'stride.verified.json')
        self.assertFalse(panels.ready(['relay-a completed 3 480 a 1', 'relay-b completed 3 480 b 1'],
                                      240, stride.rule.SEEDS))
        for name in stride.rule.SEEDS:
            folder = stride.root/name
            cmd = panels.command(folder, Path('fixture.pt'), name, folder/'controls', field=stride)
            self.assertEqual(cmd[cmd.index('--deals')+1], name+'-dev')
            self.assertEqual(cmd[cmd.index('--past')+1], str((relay.root/source.PAST).resolve()))
            self.assertEqual(cmd[cmd.index('--control-cache')+1], str((folder/'controls').resolve()))
        with self.assertRaises(ValueError):
            panels.study(relay=True, stride=True)

    def test_terminal_proof_is_recomputed(self):
        root, launch, name = peer_follow.predecessor('stride')
        self.assertEqual((root, launch, name), (source.TARGET, source.LAUNCH, 'relay.verified.json'))
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        attempt = root/'attempt'
        attempt.mkdir()
        expected = dict(games=414720, archives={'relay-a': 'a'*64, 'relay-b': 'b'*64})
        with (patch.object(source, 'TARGET', root),
              patch.object(relay_results, 'protocol', return_value=SimpleNamespace(launch=launch)),
              patch.object(relay_results, 'report', return_value=expected) as read):
            self.assertFalse(peer_follow.signed_off('stride', attempt, name))
            (attempt/name).write_text(json.dumps(expected))
            self.assertTrue(peer_follow.signed_off('stride', attempt, name))
            read.assert_called_once_with(attempt)
            (attempt/name).write_text(json.dumps(dict(expected, games=1)))
            with self.assertRaisesRegex(RuntimeError, 'predecessor proof'):
                peer_follow.signed_off('stride', attempt, name)


if __name__ == '__main__':
    unittest.main()
