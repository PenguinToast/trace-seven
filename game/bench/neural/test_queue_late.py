"""Check E834 through the actual E449 queue setup, stopping before any worker starts."""
from contextlib import chdir
from hashlib import sha256
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_late as late
from queue_window_curve import encode


def argv(name):
    return ['native_trial.py', '.neural/'+name, '--window-curve', '40', '--scratch',
            late.SCRATCH[name], '--past', late.PAST, '--exe', late.EXE]


class StopBeforeRollout(Exception):
    pass


class LateQueueTest(unittest.TestCase):
    def test_paired_control_schedule_with_separate_recovery_and_control_paths(self):
        for name, control in late.CONTROLS.items():
            job = late.job(argv(name))
            self.assertEqual(job['outputs'], ['.neural/'+name, '.neural/'+name+'-controls'])
            self.assertEqual(late.SEEDS[name], late.window.SEEDS[control])
            for slot in (0, 1):
                self.assertEqual(late.WORKLOADS[f'{name}-{slot}'], late.window.WORKLOADS[f'{control}-{slot}'])
            for index, bad in ((1, '.neural/'+control), (5, late.PAST), (7, late.SCRATCH[name])):
                request = argv(name)
                request[index] = bad
                with self.assertRaises(ValueError):
                    late.job(request)

    def test_window_admission_including_smoke_and_restarts(self):
        for name in late.CONTROLS:
            for smoke in (False, True):
                with self.subTest(name=name, smoke=smoke), tempfile.TemporaryDirectory() as tmp, chdir(tmp):
                    self.admission(name, smoke)

    def admission(self, name, smoke):
        control, root = late.CONTROLS[name], Path('.neural')/name
        args = argv(name) + (['--smoke'] if smoke else [])
        # E449 compares the production command with the native spelling
        # of its executable. This fixture also runs on a Windows host.
        if not smoke:
            args[-1] = str(Path(late.EXE))
        source = Path(late.SCRATCH[name])
        for path in (source, Path(late.PAST), Path(late.EXE), Path(args[0]), Path('native.py')):
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(path.name.encode())
        scripts = {f: late.queue.digest(f) for f in ('native_trial.py', 'native.py')}
        pin = late.queue.digest(source)
        seeds = [f'{control}-{i}' for i in (0, 1)]
        workload = {f'{name}-{i}': sha256(s.encode()).hexdigest() for i, s in enumerate(seeds)}
        rounds = 4 if smoke else 40
        generated = []

        def generate(cmd):
            seed = cmd[cmd.index('--seed')+1]
            self.assertEqual(seed, seeds[len(generated) % 2])
            self.assertEqual(cmd[cmd.index('--rounds')+1], str(rounds))
            generated.append(seed)
            return seed.encode()

        def validate(raw, cfg, cards):
            self.assertEqual(cfg.seed, raw.decode())
            self.assertEqual(cfg.deals, control+'-dev')
            self.assertEqual(cfg.iterations, rounds)
            return raw, [dict(games=2 if smoke else 432)]*rounds

        def gate(script, commands, **kw):
            self.assertEqual(os.environ['TRACE7_WINDOW_JOB_SHA256'], sha256(encode(late.job(args))).hexdigest())
            self.assertEqual(late.window.duplex_worker._plan(commands, smoke), ([0, 0], rounds))
            for i, command in enumerate(commands):
                self.assertEqual(command[command.index('--seed')+1], str(late.SEEDS[name][i]))
                self.assertEqual(command[command.index('--checkpoint')+1], str(root/'scratch.pt'))
                self.assertNotIn('--transfer', command)
                self.assertNotIn('--resume', command)
            raise StopBeforeRollout

        torch = SimpleNamespace(__version__='test', set_num_threads=lambda _: None,
                                cuda=SimpleNamespace(get_device_name=lambda: 'test'))
        trial = SimpleNamespace(torch=torch, schema=lambda *_: dict(version=2, cardIds=[]),
                                ARMS={'v9-pass': 'manual-compact-9-pass'}, transfer=None,
                                SCRIPT=Path(args[0]), sim_command=lambda _: ['bun', 'sim.ts'],
                                registration_rounds=validate)
        with (patch.object(sys, 'path', sys.path.copy()), patch.dict(os.environ),
              patch.dict(sys.modules, native_trial=trial, horizon_inputs=SimpleNamespace(transfer=None),
                         torch=torch, numpy=SimpleNamespace(__version__='test')),
              patch.dict(late.PARENTS, {name: pin}), patch.dict(late.WORKLOADS, workload),
              patch.object(late, 'PAST_SHA', late.queue.digest(late.PAST)),
              patch.object(late.window, 'SIM', late.queue.digest(late.EXE)),
              patch.object(late.window.prior, 'SCRIPTS', scripts),
              patch.object(late.curve.driver, 'subprocess', SimpleNamespace(check_output=generate)),
              patch.object(late.window.duplex_worker, 'run', gate)):
            os.environ.pop('TRACE7_WINDOW_SHA256', None)
            parsed = late.arguments(args)
            self.assertEqual(parsed.deals, control+'-dev')
            self.assertEqual(parsed.control_cache, Path(str(root)+'-controls'))
            for _ in range(2):
                with self.assertRaises(StopBeforeRollout):
                    late.main(args)
            self.assertEqual(generated, seeds*2)
            experiment = late.queue.read(root/'experiment.json')
            self.assertEqual(experiment['workloads'], workload)
            self.assertEqual(experiment['parent'], experiment['initial'])
            self.assertEqual((root/'scratch.pt').read_bytes(), source.read_bytes())
            (root/'lane0-workload.json').write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'Changed duplex input'):
                late.main(args)
            source.write_bytes(b'other parent')
            with self.assertRaisesRegex(ValueError, 'parent'):
                late.main(args)

    def test_optimizer_age_counts_both_passes_with_no_old_steps(self):
        def slot(n):
            return dict(step=SimpleNamespace(item=lambda: n))

        slots = {1: slot(10), 2: slot(10)}
        state = dict(optimizer=dict(state=slots))
        verifier = SimpleNamespace(verify=lambda n: dict(passes=[dict(backward=n)]*2))
        with (patch.dict(sys.modules, ordered_learner=verifier),
              patch.object(late.queue, 'read', lambda path: dict(log=int(path.name[:4])+2))):
            late.check_age(Path('lane0'), 2, state)
            slots[2] = slot(100278+10)
            with self.assertRaisesRegex(ValueError, 'fresh AdamW'):
                late.check_age(Path('lane0'), 2, state)


if __name__ == '__main__':
    unittest.main()
