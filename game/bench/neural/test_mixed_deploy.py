"""E1205 offline checks with a tiny Linux archive and no GPU or credentials."""
from contextlib import chdir
from io import BytesIO
import json
import os
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_deploy as plan
from mixed_deploy import canonical, digest
import queue_mixed as worker


class MixedDeployment(unittest.TestCase):
    def test_assignments_are_disjoint_from_single_runner_jobs(self):
        self.assertEqual((plan.INPUTS, plan.BUN, plan.package.WORKER), (worker.INPUTS, worker.BUN, worker.ACTOR))
        self.assertEqual(plan.TARGET.name, 'cloud-mixed-e1205')
        self.assertEqual(plan.lanes(), [['mixed-a0-0', 'mixed-a0-1'], ['mixed-b1-1', 'mixed-b1-0']])
        expected = [('a0', '0'), ('b1', '1'), ('a0', '1'), ('b1', '0')]
        for job, (origin, rep) in zip(plan.jobs(), expected, strict=True):
            name = 'mixed-'+origin+'-'+rep
            self.assertEqual(job, dict(name=name, args=['.neural/mixed-source/bench/neural/queue_mixed.py',
                                                       origin, rep], outputs=['.neural/'+name]))
        self.assertFalse({j['name'] for j in plan.jobs()} & {j['name'] for j in plan.prior.jobs()})
        self.assertNotEqual(plan.prior._target('mixed.json'), plan._target('mixed.json'))

    def package(self):
        folder = Path(self.enterContext(TemporaryDirectory())).resolve()
        base = folder/'base'
        base.mkdir()
        bun = b'\x7fELF-test-bun'
        files = canonical(dict(bun=digest(bun)))
        (base/'files.json').write_bytes(files)
        with tarfile.open(base/'inputs.tar.gz', 'w:gz', format=tarfile.GNU_FORMAT) as archive:
            item = tarfile.TarInfo('bun')
            item.mode, item.size = 0o700, len(bun)
            archive.addfile(item, BytesIO(bun))
        raw = {'source/'+worker.ACTOR: b'# CPU fixture', 'source/bench/rust/script.ts': b'',
               'b0.pt': b'other Runner', 'a1.pt': b'first Runner', 'origins.json': b'{}',
               'mixed.json': b'{}', 'schedule.json': b'{}', 'trace7-sim': b'\x7fELF-sim',
               'libunion_pack.so': b'\x7fELF-library'}
        self.inventory = {k: digest(v) for k, v in raw.items()}

        def stage(dest, *, smoke):
            self.assertIs(smoke, False)
            for key, data in raw.items():
                target = dest/key
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
            return self.inventory

        for target in (plan, worker):
            self.enterContext(patch.object(target, 'INPUTS', digest(canonical(self.inventory))))
            self.enterContext(patch.object(target, 'BUN', digest(bun)))
        self.enterContext(patch.object(plan, 'BASE', base))
        self.enterContext(patch.object(plan, 'FILES', digest(files)))
        self.enterContext(patch.object(plan.package, 'stage', stage))
        self.root = folder/plan.TARGET.name
        self.directory = folder/'assembled'
        plan._assemble(self.root)
        for path in ('bun', '.neural/progress-e1147'):
            (self.directory/path).chmod(0o700)

    def test_local_transport_checks_exact_inventory_worker_and_launch(self):
        self.package()
        preview = plan._read(self.root, preview=True)
        self.assertEqual(preview['files'], len(self.inventory)+3)
        self.assertEqual((self.directory/plan.INVENTORY).read_bytes(), canonical(self.inventory))
        self.assertEqual((self.directory/plan.WORKER).read_bytes(), plan._worker())
        with patch.object(plan, 'LAUNCH', '0'*64), self.assertRaisesRegex(ValueError, 'Unsealed'):
            plan._read(self.root, preview=False)
        with patch.object(plan, 'LAUNCH', preview['launch']):
            self.assertEqual(preview, plan._read(self.root, preview=False))
        with patch.object(plan, '_worker', return_value=b'changed'), self.assertRaisesRegex(ValueError, 'worker'):
            plan._read(self.root, preview=True)
        manifest = self.root/'files.json'
        changed = json.loads(manifest.read_bytes())
        changed[plan.STUDY+'b0.pt'] = 'a'*64
        manifest.write_bytes(json.dumps(changed, sort_keys=True).encode())
        with self.assertRaisesRegex(ValueError, 'inventory'):
            plan._read(self.root, preview=True)

    def test_isolated_hardlinked_inputs_and_exact_worker_arguments(self):
        self.package()
        with chdir(self.directory), patch.dict(os.environ, PATH=str(self.directory),
                                              CUBLAS_WORKSPACE_CONFIG=':4096:8',
                                              CUDA_VISIBLE_DEVICES='GPU-test'), patch.object(os, 'execv') as run:
            worker.main('b1', '1')
            source = Path.cwd()
            out = self.directory/'.neural/mixed-b1-1'
            run.assert_called_once_with(sys.executable, [sys.executable, '-IBu', worker.ACTOR,
                                                         'b1', '1', '--output', str(out)])
            self.assertEqual(os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'], '1')
        other = worker.stage(self.directory, 'b1', '0')
        self.assertNotEqual(other, source.parent)
        for root in (other, source.parent):
            self.assertEqual(plan.package._inventory(root), self.inventory)
            self.assertTrue((root/'b0.pt').samefile(self.directory/plan.STUDY/'b0.pt'))
        with self.assertRaisesRegex(ValueError, 'Existing'):
            worker.stage(self.directory, 'b1', '0')

    def test_reject_changed_inputs_assignments_and_output_reuse(self):
        self.package()
        for origin, rep in [('a1', '0'), ('b1', '2'), ('a0', '00'), ('a0', 0)]:
            with self.assertRaisesRegex(ValueError, 'assignment'):
                worker.stage(self.directory, origin, rep)
        for target in (plan.INVENTORY, 'bun', plan.STUDY+'mixed.json', plan.STUDY+'a1.pt'):
            file = self.directory/target
            raw = file.read_bytes()
            file.write_bytes(raw+b'!')
            with self.assertRaisesRegex(ValueError, 'Changed'):
                worker.stage(self.directory, 'a0', '0')
            file.write_bytes(raw)
        with chdir(self.directory), patch.dict(os.environ, PATH=str(self.directory), CUBLAS_WORKSPACE_CONFIG=':4096:8',
                                              CUDA_VISIBLE_DEVICES='GPU-one,GPU-two'), patch.object(os, 'execv') as run:
            with self.assertRaisesRegex(ValueError, 'one assigned GPU'):
                worker.main('a0', '0')
            os.environ['CUDA_VISIBLE_DEVICES'] = 'GPU-one'
            (self.directory/'.neural/mixed-a0-0').mkdir()
            with self.assertRaisesRegex(ValueError, 'histories'):
                worker.main('a0', '0')
            run.assert_not_called()


if __name__ == '__main__':
    unittest.main()
