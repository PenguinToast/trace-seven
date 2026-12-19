"""E455. Exercise E449 setup, treatment identity and timer checks on CPU."""
from contextlib import chdir
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import queue_tail as tail
from queue_tail import curve, driver, queue
import tail_policy


def timer():
    return dict(total_s=1., ordered_ppo=dict(passes=[dict(forward=3), dict(forward=3)]))


def argv(name, smoke):
    return [(HERE/'native_trial.py').as_posix(), '.neural/'+name, '--window-curve', '40',
            '--scratch', 'scratch.pt', '--past', 'past.pt', '--exe',
            *(['local.exe', '--smoke'] if smoke else [tail.EXE])]


class TailTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(tempfile.TemporaryDirectory())))
        self.enterContext(patch.object(sys, 'path', list(sys.path)))
        self.enterContext(patch.dict(os.environ))
        os.environ.pop('TRACE7_WINDOW_SHA256', None)
        Path('.neural').mkdir()

    def test_generated_once_verified_twice_distinct_paths_for_equal_deals(self):
        for name, seed, smoke in [('tail-a', 647, True), ('tail-b', 653, False)]:
            cmd = argv(name, smoke)
            root = Path(cmd[1])
            count = 4 if smoke else 40
            raw = b'identical schedules'
            workload = sha256(raw).hexdigest()
            pinned = {name+'-'+i: workload for i in '01'}
            self.assertEqual(tail.WORKLOADS[name+'-0'], tail.WORKLOADS[name+'-1'])
            self.assertEqual(tail.job(cmd)['args'], cmd[:-1] if smoke else cmd)
            for path in map(Path, cmd[5:10:2]):
                path.write_bytes(b'local')
            with patch.object(queue, 'digest', side_effect=lambda p: tail.SIM if p.as_posix() == tail.EXE
                              else tail.SCRIPTS[p.name]):
                args = tail.arguments(cmd)
            if not smoke:
                # Production _plan compares the lexical POSIX executable argument.
                args.exe = tail.EXE
            generated = Mock(return_value=raw)

            def rounds(data, cfg, cards):
                self.assertEqual((data, cfg.seed, cfg.deals, cfg.iterations),
                                 (raw, name+'-0', name+'-dev', count))
                return data, [dict(games=2 if smoke else 432)]*count

            torch = SimpleNamespace(__version__='fake', set_num_threads=lambda _: None,
                                    cuda=SimpleNamespace(get_device_name=lambda: 'fake'))
            trial = SimpleNamespace(torch=torch, schema=lambda *_: dict(cardIds=[]), transfer=None,
                                    ARMS={'v9-pass': 'pass'}, sim_command=lambda _: ['bun', 'sim'],
                                    SCRIPT=Path('sim.ts'), registration_rounds=Mock(side_effect=rounds))
            inputs = dict(native_trial=trial, torch=torch, numpy=SimpleNamespace(__version__='fake'),
                          horizon_inputs=SimpleNamespace(transfer=lambda _, p, *a: p.write_bytes(b'compact')))

            class Stop(Exception):
                pass

            def inspect(script, commands, *, smoke, timeout):
                self.assertEqual(driver.duplex_worker.__file__, tail.__file__)
                self.assertEqual(driver.duplex_worker._plan(commands, smoke), ([0, 0], count))
                self.assertEqual(queue.read(root/'experiment.json')['workloads'], pinned)
                self.assertEqual(queue.read(root/'queue.json')['args'], cmd[1:])
                self.assertEqual([c[c.index('--seed')+1] for c in commands], [str(seed)]*2)
                self.assertNotEqual(commands[0][0], commands[1][0])
                self.assertEqual([Path(c[0]).read_bytes() for c in commands], [raw]*2)
                raise Stop

            with (patch.dict(sys.modules, inputs), patch.object(tail, 'WORKLOADS', pinned),
                  patch.object(tail, 'arguments', return_value=args),
                  patch.object(curve.driver, 'subprocess', SimpleNamespace(check_output=generated)),
                  patch.object(driver.duplex_worker, 'run', side_effect=inspect), self.assertRaises(Stop)):
                tail.main(cmd)
            generated.assert_called_once()
            request, = generated.call_args.args
            self.assertEqual(request[request.index('--seed')+1], name+'-0')
            self.assertEqual(trial.registration_rounds.call_count, 2)
        self.assertEqual(driver.SEEDS['window-a'], (619, 631))
        self.assertNotIn('tail_policy.py', driver.prior.SCRIPTS)

    def test_child_routes_both_orders_rechecks_prefix_and_writes_same_timer_to_both_sinks(self):
        for name, treatment in [('tail-a', 1), ('tail-b', 0)]:
            cmd = argv(name, True)
            root = Path(cmd[1])
            root.mkdir()
            queue.receipt(root/'queue.json', dict(args=cmd[1:]))
            os.environ['TRACE7_WINDOW_JOB_SHA256'] = sha256(tail.encode(tail.job(cmd))).hexdigest()
            commands = [['unused', str(root/f'lane{i}')] for i in (0, 1)]
            for slot in (0, 1):
                enabled = slot == treatment
                expected = dict(timer(), tail_policy=enabled, tail_calls=[2, 3, 3] if enabled else [0]*3)
                lane = Path(commands[slot][1])
                lane.mkdir()
                prefix = lane/'0000.ready.json'
                queue.receipt(prefix, dict(log=[expected]))
                queue.receipt(Path('run.json'), dict(script=str(HERE/'native.py'), commands=commands,
                                                     starts=[1, 1]))

                def play(path, *, run_name, init_globals):
                    self.assertIs(tail_policy._active.get(), enabled)
                    emit = init_globals['print']
                    for i in (1, 2):
                        for row, n in [(dict(iteration=i), 2), (dict(ppo={}), 3), (dict(ppo={}), 3)]:
                            if enabled:
                                for _ in range(n):
                                    tail_policy.log_probs(SimpleNamespace(requires_grad='ppo' in row))
                            emit(json.dumps(row))
                        emit(json.dumps(timer()), flush=True)

                records = []

                def worker(folder, slot):
                    emit = lambda line, **kw: records.append(json.loads(line))
                    queue.runpy.run_path('native.py', run_name='__main__', init_globals=dict(print=emit))

                with (patch.object(queue, 'digest', side_effect=lambda p: tail.SCRIPTS[p.name]),
                      patch.object(tail_policy, 'log_probs', lambda x: x),
                      patch.object(queue, 'runpy', SimpleNamespace(run_path=play)),
                      patch.object(tail.window_worker, 'child', worker)):
                    tail.child(Path('.'), slot)
                    self.assertFalse(tail_policy._active.get())
                    self.assertEqual(records[3::4], [expected, expected])
                    queue.receipt(prefix, dict(log=[dict(expected, tail_policy=not enabled)]))
                    with self.assertRaisesRegex(ValueError, 'assignment'):
                        tail.child(Path('.'), slot)

    def test_no_silent_fallback_or_cross_treatment_coverage(self):
        for enabled, calls in [(False, [1, 0, 0]), (True, [0, 3, 3]), (True, [2, 2, 3]),
                               (True, [2, 3]), (True, [2, 3, 4]), (True, [True, 3, 3])]:
            with self.assertRaises(ValueError):
                tail.verify_timer(dict(timer(), tail_policy=enabled, tail_calls=calls), enabled)
        with self.assertRaisesRegex(ValueError, 'phase'):
            tail._Calls(True, None).score(SimpleNamespace(requires_grad=True))
        with patch.object(queue, 'digest', return_value='bad'), self.assertRaisesRegex(ValueError, 'E428'):
            tail.arguments(argv('tail-b', True))


if __name__ == '__main__':
    unittest.main()
