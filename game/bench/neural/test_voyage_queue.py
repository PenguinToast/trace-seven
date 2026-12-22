"""Voyage has its own actor, two fixed lanes and authenticated sparse packer."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as uploads
import cloud_queue as queue
import dual_queue
from test_credit_route import package
import voyage_plan as plan
import voyage_window


class VoyageQueue(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        package(self.root, plan.jobs())
        self.groups, launch, self.payload = dual_queue.plan(self.root)
        self.enterContext(patch.multiple(plan, LAUNCH=launch, PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_ordered_deployment_and_recovery(self):
        self.assertEqual([[job['name'] for _, job in lane] for lane in self.groups],
                         [['voyage-a'], ['voyage-b']])
        self.assertEqual(tuple(p.name for p in self.payload[2:]), plan.WORKERS)
        self.assertNotIn('queue_advance.py', plan.WORKERS)
        for spec in plan.jobs():
            self.assertTrue(queue.span_job(spec))
            self.assertEqual(queue.window_harness(spec), 'queue_voyage.py')
            self.assertIs(queue.window_validator(spec), voyage_window)
            loader = queue.window_loader(spec)
            self.assertIn(queue.digest(Path(voyage_window.__file__)), loader)
            self.assertNotIn('advance_window', loader)
        with self.assertRaisesRegex(ValueError, 'endpoint order'):
            dual_queue.partition(plan.jobs(), [['voyage-b'], ['voyage-a']])
        with self.assertRaisesRegex(ValueError, 'shared learner'):
            queue.harness_for(dict(plan.jobs()[0], name='voyage-c'))

    def test_wrong_root_simulator_and_length_are_rejected(self):
        other = plan.predecessor.TARGET.absolute()
        package(other, plan.jobs())
        with self.assertRaisesRegex(ValueError, 'fixed sustained pair'):
            dual_queue.plan(other)
        path = self.root/'jobs.json'
        for index, value in ((-1, plan.predecessor.EXE), (3, '40'), (5, plan.jobs()[1]['args'][5])):
            data = json.loads(path.read_bytes())
            data['jobs'] = plan.jobs()
            data['jobs'][0]['args'][index] = value
            path.write_text(json.dumps(data))
            with self.subTest(index=index), self.assertRaises(ValueError):
                dual_queue.plan(self.root)

    def test_limit_checked_at_transfer_and_in_dispatched_worker_command(self):
        size = 768 << 20
        folder = self.root/('attempt-'+'3'*32)
        for i, spec in enumerate(plan.jobs()):
            name = spec['name']
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = uploads.Job(plan.LAUNCH, i, i, spec, folder, SimpleNamespace(scope=scope))
            item = uploads.Item(job.key, name, 1, i, uploads.filename(name, 1), size, 'f'*64, True,
                                dict(attempt=folder.name, count=480, md5='a'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=size+1))
            for changed in (replace(job, key=plan.predecessor.LAUNCH), replace(job, spec=dict(spec, args=[])),
                            replace(job, slot=1-i), replace(job, index=1-i)):
                with self.assertRaises(ValueError):
                    uploads.freeze_bound(changed)
            with patch.object(plan, 'PLAN', None), self.assertRaises(ValueError):
                uploads.freeze_bound(job)
            with patch.object(uploads, 'execute', return_value='{}') as execute:
                self.assertIsNone(uploads.freeze(None, job, 1, 0, False))
            command = shlex.split(execute.call_args.args[1])
            self.assertEqual(command[-1], str(size))
            loader = queue.window_loader(spec)
            self.assertTrue(command[5].startswith(loader))
            # Exercise only the preflight part of the actual worker script.
            # Valid size must reach the deployment check. Nothing is packed.
            script = command[5][len(loader):]
            for limit in (size, 512 << 20, 4 << 30):
                argv = ['-c', *command[6:-1], str(limit)]
                error = 'Unrecognized deployment' if limit == size else 'Invalid cache limit'
                with (patch.dict(sys.modules, fcntl=Mock()), patch.object(sys, 'argv', argv),
                      patch.object(Path, 'read_bytes', return_value=b'wrong deployment'),
                      self.assertRaisesRegex(ValueError, error)):
                    exec(script, {'Path': Path})


if __name__ == '__main__':
    unittest.main()
