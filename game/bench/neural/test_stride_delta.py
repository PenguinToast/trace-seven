"""E900. Reuse only the four authenticated E859 ends, or stage ordinary inputs."""
from contextlib import chdir
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_delta as delta
import cloud_queue
import dual_queue as dual
import input_delta
import relay_plan as relay
import stride_plan as stride


class StrideDelta(unittest.TestCase):
    def test_endpoints_are_from_the_assigned_device_and_last_save(self):
        self.assertEqual(delta.STRIDE_LAUNCH, relay.LAUNCH)
        self.assertEqual(delta.STRIDE_INPUT, stride.parents.INPUTS)
        expected = {}
        for name, lane, path in stride.paths():
            job = 'relay-'+name[-1]
            slot = list(relay.SEEDS).index(job)
            folder = dual.directory_for(relay.LAUNCH, str(slot))
            expected[path] = f'{folder}/.neural/{job}/{lane}/{relay.ROUNDS-1:04d}.pt'
        self.assertEqual(delta.STRIDE_SOURCES, expected)
        with self.assertRaisesRegex(ValueError, 'Ambiguous'):
            delta._route(True, True)

    def test_verified_stride_delta_and_fallback_rebuild_the_same_package(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(chdir(root))
        random_bytes = random.Random(859).randbytes
        Path('bun').write_bytes(b'\x7fELF'+random_bytes(65536))

        def package(plan, extra):
            folder = root/plan.TARGET.name
            script = plan.PREFIX+'native_trial.py'
            files = {script: b'pass', '.neural/libcompleted_stream.so': b'\x7fELFfixture', **extra}
            for key, data in files.items():
                path = folder/'overlay'/key
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            cloud_queue.build(folder, [dict(job, inputs=[script]) for job in plan.jobs()], files, Path('bun'))
            return folder/'inputs.tar.gz'

        original = package(relay, {})
        sources = {key: str(root/f'{i}.pt') for i, key in enumerate(delta.STRIDE_SOURCES)}
        bodies = {key: random_bytes(32768) for key in sources}
        for key, path in sources.items():
            Path(path).write_bytes(bodies[key])
        target = package(stride, {**bodies, '.neural/referee-source/bench/rust/audit.ts': b'fixture'})
        expected = dual.digest(target)
        folder = dual.directory_for('c'*64, 'inputs')
        budget = object()
        args = (None, 'ssh', folder, target, expected, [(original.parent, relay.LAUNCH)], budget)

        def stage(connect, ssh, directory, files, **kwargs):
            self.assertIs(kwargs['budget'], budget)
            self.assertEqual(directory, folder)
            self.assertEqual([name for _, name in files], ['input_delta.py', 'circuit_delta.py', 'members.delta'])
            wire = files[-1][0].read_bytes()
            self.assertLess(len(wire), target.stat().st_size//10)
            Path('members.delta').write_bytes(wire)
            return 'connected', [dual.digest(path)+'  '+name for path, name in files]

        self.enterContext(patch.object(dual, 'plan', return_value=(None, relay.LAUNCH)))
        upload = self.enterContext(patch.object(dual, 'stage', side_effect=stage))
        with self.assertRaisesRegex(ValueError, 'Changed predecessor'):
            delta.stage_delta(*args)
        upload.assert_not_called()
        self.enterContext(patch.object(delta, 'STRIDE_INPUT', dual.digest(original)))
        with patch.object(dual, 'execute', side_effect=['', 'cached', '']) as run:
            self.assertEqual(dual.stage_delta(*args), ('connected', [expected+'  inputs.tar.gz']))
        for path in delta.STRIDE_SOURCES.values():
            self.assertIn(path, run.call_args_list[1].args[1])
        command = run.call_args.args[1].split('python -I -B circuit_delta.py ')[1].split()
        self.assertEqual(command[0], '--stride')
        with (patch.object(delta, 'STRIDE_SOURCES', sources),
              patch.object(delta, 'directory', return_value=str(original.parent)) as lookup):
            with self.assertRaisesRegex(ValueError, 'Changed circuit parent'):
                delta.main(['--stride', *reversed(command[1:])])
            self.assertFalse(Path('inputs.tar.gz').exists())
            delta.main(command)
            lookup.assert_called_with('inputs', relay.LAUNCH)
        self.assertEqual(Path('inputs.tar.gz').read_bytes(), target.read_bytes())
        # Without the four endpoint files, no worker should receive the specialized command.
        with patch.object(dual, 'execute', return_value=''):
            self.assertEqual(delta.stage_delta(*args), ('ssh', None))
        upload.assert_called_once()
        info = input_delta.prepare(target, [original], Path('generic.delta'))
        self.assertEqual(input_delta.apply(Path('generic.delta'), [original], Path('generic.tar.gz')), info)
        self.assertEqual(Path('generic.tar.gz').read_bytes(), target.read_bytes())


if __name__ == '__main__':
    unittest.main()
