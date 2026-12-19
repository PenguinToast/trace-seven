"""Exercise both rate assignments, queue receipts and sparse recovery without models."""
from contextlib import chdir, redirect_stdout
from hashlib import sha256
import io
import json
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
import queue_warm as warm
import warm_rate
from queue_warm import curve, driver, queue


def argv(name):
    return [(HERE/'native_trial.py').as_posix(), '.neural/'+name, '--window-curve', '40',
            '--scratch', f'.neural/study/{name}/parent.pt', '--past', warm.PAST, '--exe',
            'local/sim.exe', '--smoke']


def marker(i, record, digest):
    # One synthetic 16-observation learner batch in each of two epochs.
    padding = {k: dict(live=16, allocated=16) for k in ('steps', 'board', 'actions')}
    epoch = dict(ppo=dict(steps=16, choices=8, padding=padding))
    counts = dict(forward=1, backward=1, board=16, actions=16)
    ordered = dict(observations=16, peaks=[1, 1], passes=[counts]*2, maxima=[1, 1], fallback='none')
    log = [dict(verified=2), dict(iteration=i, decisions=8), epoch, epoch,
           dict(total_s=1, ppo_no_prefill=True, ordered_ppo=ordered,
                warm_rate=record, effective_lr=record['rate'])]
    return dict(wall_s=i+1, segment=1, log=log, files={'.pt': digest})


def optimizer(steps):
    return dict(optimizer=dict(state={0: dict(step=SimpleNamespace(item=lambda: steps))}))


class WarmQueueTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.object(sys, 'path', list(sys.path)))
        self.enterContext(patch.dict(os.environ))
        os.environ.pop('TRACE7_WINDOW_SHA256', None)
        self.enterContext(patch.dict(warm.PARENTS))
        self.enterContext(patch.dict(warm_rate.PARENTS))
        past = Path(warm.PAST)
        past.parent.mkdir(parents=True)
        past.write_bytes(b'past')
        self.enterContext(patch.object(warm, 'PAST_SHA', queue.digest(past)))
        # All generated workload, parent, checkpoint and marker hashes are real.
        digest = queue.digest
        self.enterContext(patch.object(queue, 'digest', side_effect=lambda p:
            warm.SCRIPTS[Path(p).name] if Path(p).parent == HERE else digest(p)))
        self.raw = b'joint schedule'
        self.workload = sha256(self.raw).hexdigest()
        for name, (seed, _) in warm.SEEDS.items():
            parent = Path(argv(name)[5])
            parent.parent.mkdir(parents=True)
            parent.write_bytes(f'compact {name}'.encode())
            warm.PARENTS[name] = queue.digest(parent)
            warm_rate.PARENTS[seed] = dict(warm_rate.PARENTS[seed], checkpoint=warm.PARENTS[name])
        exe = Path('local/sim.exe')
        exe.parent.mkdir()
        exe.write_bytes(b'sim')

    def test_setup_and_scoring_reuse_compact_parent_and_pair_the_exact_workload(self):
        for name, lower in [('warm-a', 1), ('warm-b', 0)]:
            cmd = argv(name)
            root, seed = Path(cmd[1]), warm.SEEDS[name][0]
            self.assertEqual(warm.job(cmd)['args'], cmd[:-1])
            generated = Mock(return_value=self.raw)
            torch = SimpleNamespace(__version__='test', set_num_threads=lambda _: None)

            def rounds(data, cfg, cards):
                self.assertEqual((cfg.seed, cfg.deals, cfg.iterations), (name+'-0', name+'-dev', 4))
                return data, [dict(games=2)]*4

            def load(path, spec, device):
                record = warm_rate.assignment(seed, path.parent.name, self.workload)
                state = optimizer(record['parent']['adam_steps']+8)
                state['metadata'] = dict(source=str(root/'scratch.pt'), teacher_free=True,
                                         games=8, ppo_no_prefill=True, warm_rate=record)
                return None, state

            trial = SimpleNamespace(
                torch=torch, schema=lambda *_: dict(version=2, cardIds=[]), SCRIPT=Path('sim.ts'),
                transfer=None, ARMS={'v9-pass': warm_rate.PROFILE}, sim_command=lambda _: ['bun', 'sim'],
                registration_rounds=Mock(side_effect=rounds), load=load, check_conversion=None,
                rate_diagnostics=Mock(return_value=[]), check_prefix=Mock(), contrast=lambda *_: (),
                summary=lambda *a, **kw: dict(games=8))

            def train(script, commands, *, smoke, timeout):
                self.assertEqual(driver.duplex_worker.__file__, warm.__file__)
                self.assertEqual(driver.duplex_worker._plan(commands, smoke), ([0, 0], 4))
                exp = queue.read(root/'experiment.json')
                self.assertEqual(exp['parent'], exp['initial'])
                self.assertEqual(exp['initial'], queue.digest(Path(cmd[5])))
                self.assertEqual(exp['seeds'], [seed, seed])
                self.assertEqual(exp['workloads'], {name+'-'+i: self.workload for i in '01'})
                for slot, args in enumerate(commands):
                    lane = Path(args[1])
                    lane.mkdir()
                    record = warm_rate.assignment(seed, lane.name, self.workload)
                    self.assertEqual(record['rate'], warm_rate.LOWER if slot == lower else warm_rate.BASE)
                    queue.receipt(lane/'args.json', dict(checkpoint=str(root/'scratch.pt'),
                        checkpoint_sha256=exp['initial'], workload_sha256=self.workload, lr=3e-6,
                        ppo_no_prefill=True, iterations=4, seed=seed))
                    with lane.with_suffix('.log').open('w') as output:
                        for i in range(4):
                            stem = lane/f'{i:04d}'
                            stem.with_suffix('.pt').write_bytes(bytes([i]))
                            row = marker(i, record, queue.digest(stem.with_suffix('.pt')))
                            queue.receipt(stem.with_suffix('.ready.json'), row)
                            for entry in row['log']:
                                print(json.dumps(entry), file=output)
                return dict(runs=[dict(slot=i, start_iteration=0) for i in (0, 1)])

            with (patch.dict(sys.modules, native_trial=trial, numpy=SimpleNamespace(__version__='test'),
                             torch=torch), patch.object(curve.driver, 'subprocess', SimpleNamespace(check_output=generated)),
                  patch.object(driver.duplex_worker, 'run', train), patch.object(curve, '_round'),
                  patch.object(curve, 'panel', return_value=[]) as panel, redirect_stdout(io.StringIO())):
                warm.main(cmd)
            generated.assert_called_once()
            self.assertEqual(trial.registration_rounds.call_count, 2)
            trial.check_prefix.assert_called_once_with(root/'lane0', root/'lane1', 1, identical_updates=False)
            self.assertEqual(trial.rate_diagnostics.call_count, 2)
            self.assertEqual([c.args[1] for c in panel.call_args_list],
                             ['direct', 'lane0-4', 'lane1-4', 'lane0-1', 'lane1-1'])
            self.assertEqual(queue.read(root/'study.json')['resumed'], False)
            self.assertIsNone(trial.check_conversion)
        self.assertNotIn('warm_rate.py', driver.prior.SCRIPTS)
        self.assertEqual(warm.pair.SEEDS['tail-a'], (647, 647))

    def test_sparse_prefix_binds_omitted_timers_and_inherited_optimizer_age(self):
        cmd = argv('warm-b')
        root = Path(cmd[1])
        root.mkdir()
        queue.receipt(root/'queue.json', dict(args=cmd[1:]))
        (root/'scratch.pt').write_bytes(Path(cmd[5]).read_bytes())
        job = sha256(warm.encode(warm.job(cmd))).hexdigest()
        os.environ['TRACE7_WINDOW_JOB_SHA256'] = job
        commands = [driver._smoke_command(root, i, 677, Path(cmd[9]), True) for i in (0, 1)]
        queue.receipt(Path('run.json'), dict(script=str(HERE/'native.py'), commands=commands,
                                             starts=[3, 2], smoke=True, rounds=4))
        for slot, length in enumerate((3, 2)):
            lane = Path(commands[slot][1])
            lane.mkdir()
            Path(commands[slot][0]).write_bytes(self.raw)
            record = warm_rate.assignment(677, lane.name, self.workload)
            for i in range(length):
                data = bytes([slot, i])
                if slot or i != 1:
                    (lane/f'{i:04d}.pt').write_bytes(data)
                queue.receipt(lane/f'{i:04d}.ready.json', marker(i, record, sha256(data).hexdigest()))
        manifest = checkpoint_window.committed(root, 5, rounds=4, mid=1)
        raw = warm.encode(dict(manifest, version=2, job_sha256=job, terminal=False))
        (root/'window.json').write_bytes(raw)
        os.environ['TRACE7_WINDOW_SHA256'] = sha256(raw).hexdigest()

        def resume(folder, slot):
            self.assertIs(queue.prefix.func, checkpoint_window.prefix)
            age = warm_rate.PARENTS[677]['adam_steps'] + (6 if slot == 0 else 4)
            with self.assertRaisesRegex(ValueError, 'AdamW age'):
                warm_rate.restore(None, None, optimizer(age-1), None, None)
            warm_rate.restore(None, None, optimizer(age), None, None)

        with (patch.object(driver.duplex_worker, '_child', resume),
              patch.object(warm_rate, 'restore') as restored):
            for slot in (0, 1):
                warm.child(Path('.'), slot)
            self.assertEqual(restored.call_count, 2)
            omitted = root/'lane0/0001.ready.json'
            row = queue.read(omitted)
            row['log'][-1]['effective_lr'] = warm_rate.BASE
            queue.receipt(omitted, row)
            with self.assertRaisesRegex(ValueError, 'timer'):
                warm.child(Path('.'), 0)
            commands[1][commands[1].index('--seed')+1] = '673'
            queue.receipt(Path('run.json'), dict(queue.read(Path('run.json')), commands=commands))
            with self.assertRaisesRegex(ValueError, 'command'):
                warm.child(Path('.'), 1)

    def test_crossed_parent_and_past_rejected_before_worker(self):
        cmd = argv('warm-a')
        cmd[5] = argv('warm-b')[5]
        with self.assertRaisesRegex(ValueError, 'named warm parent'):
            warm.job(cmd)
        Path(warm.PAST).write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'Past'):
            warm.main(argv('warm-b'))


if __name__ == '__main__':
    unittest.main()
