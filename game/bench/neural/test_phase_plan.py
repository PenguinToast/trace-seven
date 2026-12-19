"""Check the isolated E304 build using tiny synthetic frozen inputs."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import phase_plan as phase


class PhasePlanTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = self.root = Path(tmp.name).resolve()
        self.train = str(Path(phase.MODULE).with_name('train.py').as_posix())
        self.worker = b'import train\n'
        self.manifest = {}
        for name, data in [('bun', b'\x7fELFfixture'), (self.train, b'# unchanged\r\n')]:
            path = root / 'overlay' / name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(data)
            self.manifest[name] = sha256(data).hexdigest()
        self.base = dict(version=1, image=phase.cloud_queue.IMAGE, inputs='0'*64, jobs=[])
        phase.assemble(root, self.manifest, self.worker)
        self.plan, self.lanes, self.files = phase.read_plan(root)
        pins = patch.multiple(phase, PLAN=phase.fingerprint([self.plan, self.lanes, self.files]),
                             LAUNCH=phase.dual_queue.plan(root)[1])
        pins.start()
        self.addCleanup(pins.stop)

    def verify(self):
        return phase.verify(self.root, self.base, self.manifest, self.worker)

    def test_only_driver_added_with_opposite_orders_and_no_published_models(self):
        self.assertEqual(self.verify()['files'], 3)
        self.assertEqual(self.files[self.train], self.manifest[self.train])
        self.assertEqual(self.lanes, [['phase-a-0'], ['phase-a-1']])
        self.assertEqual(self.plan['jobs'], [
            dict(name=f'phase-a-{i}', args=['.neural/recent-source/bench/neural/phase_bench.py', '--order', order],
                 outputs=[]) for i, order in enumerate(['serial-first', 'overlap-first'])])
        with self.assertRaises(FileExistsError):
            phase.assemble(self.root, self.manifest, b'changed')
        self.verify()

    def test_rejects_relabelled_comparison_changed_trainer_or_damaged_archive(self):
        for mutate in ('order', 'output', 'trainer'):
            with self.subTest(mutate=mutate):
                path = self.root / ('files.json' if mutate == 'trainer' else 'jobs.json')
                original = path.read_bytes()
                obj = json.loads(original)
                if mutate == 'trainer':
                    obj[self.train] = 'f'*64
                    path.write_bytes(json.dumps(obj, sort_keys=True).encode())
                else:
                    job = obj['jobs'][1]
                    if mutate == 'output':
                        job['outputs'] = ['.neural/phase-a-1']
                    else:
                        job['args'][-1] = 'serial-first'
                    path.write_bytes(phase.windows_json(obj))
                with self.assertRaisesRegex(ValueError, 'commands, lanes or input manifest'):
                    self.verify()
                path.write_bytes(original)
        with (self.root / 'inputs.tar.gz').open('ab') as archive:
            archive.write(b'changed')
        with self.assertRaisesRegex(ValueError, 'compressed package'):
            self.verify()
