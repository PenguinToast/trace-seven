"""Line reuses the four Voyage starts, never its outputs or upload scope."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as backup
import circuit_delta
import cloud_queue as queue
import dual_queue as dual
import input_delta
import line_plan as line
from queue_archive import QueueArchive
import voyage_plan as voyage


class LineDeployment(unittest.TestCase):
    def test_shared_job_names_cannot_cross_upload_destinations(self):
        for slot, name in enumerate(queue.VOYAGE):
            jobs, items = [], []
            for plan in (voyage, line):
                run = plan.TARGET.name
                store = SimpleNamespace(root=f'{run}/scratch/v1/', run=run, client=None, bucket=None)
                archive = QueueArchive(store, name, plan.LAUNCH)
                folder = plan.TARGET/('attempt-'+'a'*32)
                job = backup.Job(plan.LAUNCH, slot, slot, plan.jobs()[slot], folder, archive)
                item = backup.Item(job.key, name, 1, slot, backup.filename(name, 1), 768 << 20,
                                   'f'*64, False, dict(md5='b'*32, count=1, attempt=folder.name))
                self.assertEqual(backup.freeze_bound(job), item.size)
                job.check(item)
                jobs.append(job)
                items.append(item)
            original, replay = jobs
            self.assertNotEqual(replay.directory, original.directory)
            self.assertNotEqual(replay.archive.root, original.archive.root)
            self.assertEqual(items[0].name, items[1].name)
            for i, job in enumerate(jobs):
                other = jobs[1-i]
                for change in (dict(folder=other.folder), dict(spec=other.spec), dict(key=other.key),
                               dict(index=1-slot), dict(slot=1-slot)):
                    with self.assertRaises(ValueError):
                        backup.freeze_bound(replace(job, **change))
                with self.assertRaises(ValueError):
                    job.check(items[1-i])
                with self.assertRaises(ValueError):
                    replace(job, archive=other.archive).check(items[i])
                with self.assertRaises(ValueError):
                    job.check(replace(items[i], size=items[i].size+1))

    def test_staging_uses_voyage_inputs_only_and_checks_the_base(self):
        # Unlike a continuation, the four starts are already in the input archive.
        self.enterContext(chdir(Path(self.enterContext(TemporaryDirectory())).resolve()))
        Path('bun').write_bytes(b'\x7fELFruntime')
        random_bytes = random.Random(1534).randbytes
        bodies = {path: random_bytes(32768) for _, _, path in line.paths()}
        self.assertEqual(len(bodies), 4)

        def package(plan):
            root = Path(plan.TARGET.name)
            trial = plan.PREFIX+'native_trial.py'
            data = {trial: b'pass', plan.EXE: b'\x7fELFfixture', **bodies}
            if plan is line:
                data.update({line.PREFIX+name: b'# credit' for name in line.CREDIT})
            for name, content in data.items():
                file = root/'overlay'/name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_bytes(content)
            (root/'lanes.json').write_text(json.dumps([[name] for name in queue.VOYAGE]))
            queue.build(root, [dict(job, inputs=[trial]) for job in plan.jobs()], data, Path('bun'))
            _, launch, files = dual.plan(root)
            self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
            return root/'inputs.tar.gz', launch

        base, old = package(voyage)
        target, new = package(line)
        folder = dual.directory_for(new, 'inputs')
        self.assertNotIn(target.parent.name, circuit_delta.ENDPOINT_RUNS)
        self.assertNotEqual(old, new)
        args = (None, 'ssh', folder, target, dual.digest(target), [(base.parent, old)], None)

        def stage(connect, ssh, directory, files, *, budget):
            self.assertEqual(directory, folder)
            self.assertEqual([name for _, name in files], ['input_delta.py', 'members.delta'])
            bundle = files[-1][0]
            self.assertLess(bundle.stat().st_size, target.stat().st_size//10)
            restored = Path('restored.tar.gz')
            with self.assertRaisesRegex(ValueError, 'changed base'):
                input_delta.apply(bundle, [target], restored)
            self.assertFalse(restored.exists())
            input_delta.apply(bundle, [base], restored)
            self.assertEqual(restored.read_bytes(), target.read_bytes())
            return ssh, [dual.digest(path)+'  '+name for path, name in files]

        with patch.object(dual, 'stage', side_effect=stage), \
                patch.object(dual, 'execute', side_effect=['', 'cached', '']) as call:
            self.assertEqual(dual.stage_delta(*args), ('ssh', [dual.digest(target)+'  inputs.tar.gz']))
        source = dual.directory_for(old, 'inputs')+'/inputs.tar.gz'
        self.assertIn(dual.digest(base)+'  '+source, call.call_args_list[1].args[1])
        self.assertTrue(call.call_args.args[1].endswith(' inputs.tar.gz '+source))
        with patch.object(dual, 'stage') as send, patch.object(dual, 'execute', return_value=''):
            self.assertEqual(dual.stage_delta(*args), ('ssh', None))
            send.assert_not_called()


if __name__ == '__main__':
    unittest.main()
