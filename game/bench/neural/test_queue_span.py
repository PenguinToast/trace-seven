"""E542. Check distinct deal streams, long and pilot clocks, and warm sparse restarts."""
from contextlib import chdir, redirect_stdout
from hashlib import sha256
import io
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import checkpoint_window
import horizon_inputs
import queue_span as span
from queue_span import curve, driver, queue, warm
import span_rate
import span_window
from test_queue_warm import marker, optimizer


def argv(name, smoke):
    return [(HERE/'native_trial.py').as_posix(), '.neural/'+name, '--window-curve', '240',
            '--scratch', f'.neural/study/{name}/parent.pt', '--past', span.PAST, '--exe',
            span.EXE, *(['--smoke'] if smoke else [])]


class SpanQueue(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.object(sys, 'path', list(sys.path)))
        self.enterContext(patch.dict(os.environ))
        os.environ.pop('TRACE7_WINDOW_SHA256', None)
        self.enterContext(patch.object(warm, '_adapter', return_value=span_rate))
        self.enterContext(patch.dict(span.PARENTS))
        self.enterContext(patch.dict(span.WORKLOADS))
        for path in (Path(span.EXE), Path(span.PAST)):
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(path.name.encode())
        # The production child and its exe argument both use Linux separators.
        self.enterContext(patch.object(span, 'EXE', str(Path(span.EXE))))
        self.enterContext(patch.object(span, 'SIM', queue.digest(span.EXE)))
        self.enterContext(patch.object(warm, 'PAST_SHA', queue.digest(span.PAST)))
        self.enterContext(patch.object(span, 'SCRIPTS', {k: queue.digest(HERE/k)
                                                        for k in ('native.py', 'native_trial.py')}))
        for name in span.SEEDS:
            path = Path(argv(name, False)[5])
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(name.encode())
            span.PARENTS[name] = queue.digest(path)
            self.enterContext(patch.dict(span_rate.PARENTS[name], checkpoint=span.PARENTS[name]))
        for label in span.WORKLOADS:
            span.WORKLOADS[label] = sha256(label.encode()).hexdigest()

    def test_independent_native_commands_and_evaluation_points(self):
        torch = SimpleNamespace(__version__='test', set_num_threads=lambda _: None,
                                cuda=SimpleNamespace(get_device_name=lambda: 'mock'))
        for name, smoke in (('span-a', False), ('span-b', True)):
            cmd = argv(name, smoke)
            root, seeds = Path(cmd[1]), span.SEEDS[name]
            end, mid, games = (4, 1, 2) if smoke else (240, 120, 432)
            labels = []

            def rounds(data, cfg, cards):
                self.assertEqual(data, cfg.seed.encode())
                self.assertEqual((cfg.iterations, cfg.slots), (end, 2 if smoke else 384))
                labels.append(cfg.seed)
                return data, [dict(games=games)]*end

            def train(script, commands, *, smoke, timeout):
                self.assertEqual(driver.duplex_worker.__file__, span.__file__)
                self.assertEqual(timeout, 4200 if smoke else 18000)
                self.assertEqual(driver.duplex_worker._plan(commands, smoke), ([0, 0], end))
                self.assertEqual(labels, [name+'-0', name+'-1'])
                self.assertEqual(queue.read(root/'experiment.json')['seeds'], list(seeds))
                for i, args in enumerate(commands):
                    self.assertEqual([args[args.index(k)+1] for k in
                                      ('--seed', '--iterations', '--epochs', '--audit-workers')],
                                     [str(seeds[i]), str(end), '2', '2' if smoke else '12'])
                    lane = Path(args[1])
                    lane.mkdir()
                    record = span_rate.assignment(seeds[i], lane.name, queue.digest(args[0]))
                    self.assertEqual(record['rate'], 3e-6)
                    # Model-free, but run warm._prefix on every update in both lanes.
                    for j in range(end):
                        (lane/f'{j:04d}.ready.json').write_bytes(warm.encode(marker(j, record, 'e'*64)))
                return dict(runs=[dict(slot=i, start_iteration=0) for i in range(2)])

            trial = SimpleNamespace(torch=torch, schema=lambda *_: dict(version=2, cardIds=[]),
                                    SCRIPT=Path('sim.ts'), transfer=None, ARMS={'v9-pass': span_rate.PROFILE},
                                    sim_command=lambda _: ['bun', 'sim'], registration_rounds=rounds,
                                    check_conversion=None, rate_diagnostics=None, contrast=lambda *_: ())
            generate = lambda args: args[args.index('--seed')+1].encode()
            with (patch.dict(sys.modules, native_trial=trial, torch=torch, numpy=SimpleNamespace(__version__='test')),
                  patch.object(curve.driver, 'subprocess', SimpleNamespace(check_output=generate)),
                  patch.object(driver.duplex_worker, 'run', train),
                  patch.object(curve.driver, 'summarize', return_value={}),
                  patch.object(span_window, '_reviewer', return_value=Mock()),
                  patch.object(curve, '_round'), patch.object(curve, 'panel', return_value=[]) as panel,
                  redirect_stdout(io.StringIO())):
                span.main(cmd)
            self.assertEqual([c.args[1] for c in panel.call_args_list],
                             ['direct', f'lane0-{end}', f'lane1-{end}', f'lane0-{mid}', f'lane1-{mid}'])
            self.assertEqual(driver.prior.ROUNDS, 40)

    def test_resume_binds_the_omitted_first_timer_and_restored_optimizer(self):
        cmd = argv('span-b', False)
        root = Path(cmd[1])
        root.mkdir()
        (root/'scratch.pt').write_bytes(Path(cmd[5]).read_bytes())
        queue.receipt(root/'queue.json', dict(args=cmd[1:]))
        job = sha256(warm.encode(span.job(cmd))).hexdigest()
        os.environ['TRACE7_WINDOW_JOB_SHA256'] = job
        with patch.object(curve.driver, 'ROUNDS', 240):
            commands = [curve.driver.command(root, i, seed, span.EXE, False)
                        for i, seed in enumerate(span.SEEDS[root.name])]
        queue.receipt(Path('run.json'), dict(script=(HERE/'native.py').as_posix(), commands=commands,
                                            rounds=240, starts=[2, 1], smoke=False))
        for i, args in enumerate(commands):
            lane = Path(args[1])
            lane.mkdir()
            Path(args[0]).write_bytes(f'span-b-{i}'.encode())
            record = span_rate.assignment(span.SEEDS[root.name][i], lane.name, queue.digest(args[0]))
            for j in range(2-i):
                data = bytes([i, j])
                if i or j:
                    (lane/f'{j:04d}.pt').write_bytes(data)
                queue.receipt(lane/f'{j:04d}.ready.json', marker(j, record, sha256(data).hexdigest()))
        with span_window.scope():
            manifest = checkpoint_window.committed(root, 3, rounds=240, mid=120)
        raw = warm.encode(dict(manifest, version=2, job_sha256=job, terminal=False))
        (root/'window.json').write_bytes(raw)
        os.environ['TRACE7_WINDOW_SHA256'] = sha256(raw).hexdigest()

        def resume(folder, slot):
            self.assertEqual(queue.prefix.keywords['mid'], 120)
            age = 31504 + 2*(2-slot)
            with self.assertRaisesRegex(ValueError, 'AdamW age'):
                span_rate.restore(None, None, optimizer(age-1), None, None)
            span_rate.restore(None, None, optimizer(age), None, None)

        with patch.object(driver.duplex_worker, '_child', resume), patch.object(span_rate, 'restore') as restore:
            for slot in (0, 1):
                span.child(Path('.'), slot)
            self.assertEqual(restore.call_count, 2)
            path = root/'lane0/0000.ready.json'
            altered = queue.read(path)
            altered['log'][-1]['warm_rate']['seed'] = 797
            queue.receipt(path, altered)
            with self.assertRaisesRegex(ValueError, 'timer'):
                span.child(Path('.'), 0)


if __name__ == '__main__':
    unittest.main()
