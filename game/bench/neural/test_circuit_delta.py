"""The worker may reuse only byte-identical endpoints from the assigned study."""
from contextlib import chdir
from pathlib import Path
import random
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_delta as transfer


class CircuitDelta(unittest.TestCase):
    def test_relay_uses_the_two_signed_devices_and_final_update(self):
        import circuit_plan
        import dual_queue
        import relay_plan
        self.assertEqual(transfer.RELAY_LAUNCH, circuit_plan.LAUNCH)
        expected = {}
        for job, lane, path in relay_plan.paths():
            prior = 'circuit-'+job[-1]
            slot = list(circuit_plan.SEEDS).index(prior)
            folder = dual_queue.directory_for(circuit_plan.LAUNCH, str(slot))
            expected[path] = f'{folder}/.neural/{prior}/{lane}/{circuit_plan.ROUNDS-1:04d}.pt'
        self.assertEqual(len(expected), 4)
        self.assertEqual(transfer.RELAY_SOURCES, expected)

    def test_relay_stages_only_a_verified_delta_and_rejects_swapped_weights(self):
        import dual_queue as dual
        root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.enterContext(chdir(root))
        original = root/'cloud-circuit-e851'/'inputs.tar.gz'
        target = root/'cloud-relay-e859'/'inputs.tar.gz'
        original.parent.mkdir()
        target.parent.mkdir()
        bodies = {key: random.Random(i).randbytes(32768) for i, key in enumerate(transfer.RELAY_SOURCES)}
        sources = {key: str(root/f'{i}.pt') for i, key in enumerate(bodies)}
        for key, path in sources.items():
            Path(path).write_bytes(bodies[key])
        transfer._base(original, dict.fromkeys(transfer.SOURCES, b'previous'))
        transfer._base(target, bodies, relay=True)
        sha = dual.digest(target)
        directory = dual.directory_for('b'*64, 'inputs')
        ledger = object()
        bases = [(original.parent, transfer.RELAY_LAUNCH)]

        def upload(connect, ssh, folder, files, *, budget):
            self.assertIs(budget, ledger)
            self.assertEqual(folder, directory)
            self.assertEqual([name for _, name in files], ['input_delta.py', 'circuit_delta.py', 'members.delta'])
            wire = files[-1][0].read_bytes()
            self.assertLess(len(wire), target.stat().st_size//10)
            Path('members.delta').write_bytes(wire)
            return 'reconnected', [dual.digest(path)+'  '+name for path, name in files]

        args = (None, 'ssh', directory, target, sha, bases, ledger)
        self.enterContext(patch.object(dual, 'plan', return_value=(None, transfer.RELAY_LAUNCH)))
        stage = self.enterContext(patch.object(dual, 'stage', side_effect=upload))
        with self.assertRaisesRegex(ValueError, 'Changed predecessor'):
            transfer.stage_delta(*args)
        stage.assert_not_called()
        self.enterContext(patch.object(transfer, 'RELAY_INPUT', dual.digest(original)))
        with patch.object(dual, 'execute', side_effect=['', 'cached', '']) as execute:
            self.assertEqual(dual.stage_delta(*args), ('reconnected', [sha+'  inputs.tar.gz']))
        for path in transfer.RELAY_SOURCES.values():
            self.assertIn(path, execute.call_args_list[1].args[1])
        worker, command = execute.call_args.args
        self.assertEqual(worker, 'reconnected')
        argv = command.split('python -I -B circuit_delta.py ')[1].split()
        self.assertEqual(argv[0], '--relay')
        self.enterContext(patch.object(transfer, 'RELAY_SOURCES', sources))
        lookup = self.enterContext(patch.object(transfer, 'directory', return_value=str(original.parent)))
        with self.assertRaisesRegex(ValueError, 'Changed circuit parent'):
            transfer.main([argv[0], *reversed(argv[1:])])
        self.assertFalse(Path('inputs.tar.gz').exists())
        transfer.main(argv)
        lookup.assert_called_with('inputs', transfer.RELAY_LAUNCH)
        self.assertEqual(Path('inputs.tar.gz').read_bytes(), target.read_bytes())
        with self.assertRaises(FileExistsError):
            transfer.main(argv)

    def test_roundtrip_and_changed_endpoint(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            files = {key: str(root/f'{i}.pt') for i, key in enumerate(transfer.SOURCES)}
            train = {key: random.Random(i).randbytes(8192) for i, key in enumerate(files)}
            for key, file in files.items():
                Path(file).write_bytes(train[key])
            old, target, wire, out = [root/name for name in ('old', 'target', 'bundle', 'out')]
            transfer._base(old, dict.fromkeys(files, b'other weights'))
            transfer._base(target, train)
            expected = transfer._digest(target)
            with self.assertRaises(ValueError):
                transfer.prepare(target, '0'*64, old, wire)
            with patch.object(transfer, 'SOURCES', files):
                info, pins = transfer.prepare(target, expected, old, wire)
                self.assertLess(info['bundle_size'], info['size']//10)
                self.assertEqual(transfer.apply(wire, old, out, pins), info)
                self.assertEqual(out.read_bytes(), target.read_bytes())
                first = Path(next(iter(files.values())))
                for changed in (b'bad', b'X'*8192):
                    first.write_bytes(changed)
                    with self.assertRaises(ValueError):
                        transfer.apply(wire, old, root/'bad', pins)
                    self.assertFalse((root/'bad').exists())


if __name__ == '__main__':
    unittest.main()
