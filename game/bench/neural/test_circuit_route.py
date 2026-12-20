"""Ensure a circuit cannot run as a 40-update fork or retire the wrong generation."""
from types import SimpleNamespace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import circuit_plan as plan
import circuit_window
import cloud_queue as queue
import dual_queue
import frontier_plan as prior
import peer_follow
import stream_space


class Circuit(unittest.TestCase):
    def test_ordered_continuation_and_real_packer(self):
        root = Path(self.enterContext(TemporaryDirectory())) / plan.TARGET.name
        root.mkdir()
        archive = root/'inputs.tar.gz'
        archive.write_bytes(b'package')
        package = dict(version=1, image=queue.IMAGE, inputs=queue.digest(archive))
        a, b = plan.jobs()

        def stage(*jobs, reverse=False):
            lanes = [[j['name']] for j in jobs]
            (root/'lanes.json').write_text(json.dumps(lanes[::-1] if reverse else lanes))
            (root/'jobs.json').write_text(json.dumps(dict(package, jobs=jobs)))
            return dual_queue.plan(root)

        self.assertEqual(tuple(p.name for p in stage(a, b)[2][2:]), plan.WORKERS)
        for pair in [(b, a), (a,), (a, prior.jobs()[1]), tuple(prior.jobs())]:
            with self.assertRaises(ValueError):
                stage(*pair)
        with self.assertRaises(ValueError):
            stage(a, b, reverse=True)
        for index, replacement in [(3, '40'), (5, b['args'][5]), (9, prior.EXE)]:
            args = a['args'].copy()
            args[index] = replacement
            with self.assertRaises(ValueError):
                stage(dict(a, args=args), b)
        self.assertIs(queue.window_validator(a), circuit_window)
        self.assertIn(queue.digest(Path(circuit_window.__file__)), queue.window_loader(b))
        self.assertNotIn('circuit_window', queue.window_loader(prior.jobs()[0]))

    def test_remote_packer_accepts_exact_circuit_reservation(self):
        # Exercise the actual preflight embedded in the remote command. End at
        # the deployment check before the packer can open a lock or write files.
        from unittest.mock import Mock
        for spec in plan.jobs():
            name = spec['name']
            job = SimpleNamespace(spec=spec, key=plan.LAUNCH, name=name)
            limit = async_cloud.freeze_bound(job)
            self.assertEqual(limit, 768 << 20)
            for label, size, reason in [(name, limit, 'Unrecognized deployment'),
                                        (name, limit+1, 'Invalid staging limit'),
                                        ('frontier-a', limit, 'Invalid staging limit')]:
                args = ['-c', '0', label, '1', 'candidate', 'partial', '0', 'wrong', 'wrong', str(size)]
                with patch.dict(sys.modules, fcntl=Mock()), patch.object(sys, 'argv', args), \
                        patch.object(Path, 'read_bytes', return_value=b'wrong deployment'), \
                        self.assertRaisesRegex(ValueError, reason):
                    exec(async_cloud._FREEZE, {'Path': Path})

    def test_bound_and_authenticated_predecessor(self):
        self.assertEqual(peer_follow.predecessor('circuit'),
                         (prior.TARGET, prior.LAUNCH, 'frontier.verified.json'))
        self.assertEqual(stream_space.upload_limit(plan.TARGET.name), 2_000_000_000)
        with patch.object(plan, 'LAUNCH', 'a'*64):
            spec = plan.jobs()[0]
            job = SimpleNamespace(spec=spec, key=plan.LAUNCH, name=spec['name'])
            self.assertLess(2*async_cloud.freeze_bound(job), stream_space.upload_limit(plan.TARGET.name))
            job.key = prior.LAUNCH
            self.assertEqual(async_cloud.freeze_bound(job), async_cloud.MAX_BYTES)
        common = dict(launch=prior.LAUNCH, committed=False)
        slots = {k: dict(files=653, bytes=356049595, missing=0) for k in ('0', '1')}
        inputs = dict(common, seed=False, total_bytes=712099190, slots=slots)
        tapes = dict(common, files=480, batches=[{}, {}], total_bytes=180000000)
        previews = dict(inputs=inputs, tapes=tapes)
        stream_space.inventory(previews, prior)
        for edit in (dict(seed=True), dict(launch=plan.LAUNCH), dict(slots={'1': slots['1']})):
            with self.assertRaises(RuntimeError):
                stream_space.inventory(dict(previews, inputs=inputs | edit), prior)


if __name__ == '__main__':
    unittest.main()
