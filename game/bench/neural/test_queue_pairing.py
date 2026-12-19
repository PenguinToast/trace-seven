"""E494 schedule generation, duplex launch and sparse restart checks on CPU."""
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
import integrated_evidence
import ordered_actor
import ordered_submit
import queue_pairing as pair
from queue_pairing import curve, driver, pairing_probe, queue


def argv(name, smoke):
    return [(HERE/'native_trial.py').as_posix(), '.neural/'+name, '--window-curve', '40',
            '--scratch', 'scratch.pt', '--past', 'past.pt', '--exe',
            *(['local.exe', '--smoke'] if smoke else [pair.EXE])]


def rotation(name):
    """A full-size schedule with 613 synthetic card IDs and real frozen identity ratings."""
    def deck(i, seat, fmt):
        side = pairing_probe.SIDES[seat]
        identity = ('a_teia_ip_recovery', 'mercury_chrome_libertador')[seat]
        return dict(side=side, format=fmt, identity=identity, cards={str((2*i+seat) % 611): 1})

    pairs = [[deck(i, s, fmt) for s in (0, 1)] for i, fmt in enumerate(pairing_probe.POOL)]
    rows = [dict(seed=f'{name}-0/{i}/0', games=432, parallel=128, pairs=pairs) for i in range(40)]
    return pairing_probe.encode(dict(rounds=rows)) + b'\n'


def marker(data):
    update = dict(rollout_sha256='rollout', behavior_sha256='behavior', teacher_free=True, decisions=7)
    return dict(files={'.pt': sha256(data).hexdigest()}, segment=0, cpu=[1], cuda=None, shuffle={'state': 3},
                log=[update, dict(ppo={'loss': 1}), dict(ppo={'loss': 2}), {}])


class PairingTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(tempfile.TemporaryDirectory())))
        self.enterContext(patch.object(sys, 'path', list(sys.path)))
        self.enterContext(patch.dict(os.environ))
        os.environ.pop('TRACE7_WINDOW_SHA256', None)
        Path('.neural').mkdir()

    def test_full_rotation_before_pilot_selection_and_swapped_treatments(self):
        for name, seed, smoke, treatment in [('pairing-a', 701, True, 1), ('pairing-b', 709, False, 0)]:
            cmd = argv(name, smoke)
            root = Path(cmd[1])
            count = 4 if smoke else 40
            stock = rotation(name)
            paired = pairing_probe.transform(stock, pair.RATINGS)
            pinned = {f'{name}-{slot}': sha256(data).hexdigest()
                      for slot, data in [(treatment, paired), (1-treatment, stock)]}
            self.assertEqual(pair.job(cmd)['args'], cmd[:-1] if smoke else cmd)
            for path in map(Path, cmd[5:10:2]):
                path.write_bytes(b'local')
            with patch.object(queue, 'digest', side_effect=lambda p: pair.SIM if p.as_posix() == pair.EXE
                              else pair.SCRIPTS[p.name]):
                args = pair.arguments(cmd)
            if not smoke:
                args.exe = pair.EXE  # production executable is a lexical POSIX argument
            generated = Mock(return_value=stock)

            def rounds(data, cfg, cards):
                self.assertEqual((cfg.seed, cfg.deals, cfg.iterations), (name+'-0', name+'-dev', count))
                rows = json.loads(data)['rounds']
                self.assertEqual(len(rows), count)
                for i, row in enumerate(rows):
                    self.assertEqual(row['seed'], f'{name}-0/{i}/0')
                    seen = {k for p in row['pairs'] for d in p for k in (d['identity'], *d['cards'])}
                    self.assertEqual(len(seen), 613)
                    if smoke:
                        row.update(games=2, parallel=2, pairs=[row['pairs'][0], row['pairs'][-1]])
                return (json.dumps(dict(rounds=rows)).encode() if smoke else data), rows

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
                self.assertEqual(driver.duplex_worker.__file__, pair.__file__)
                self.assertEqual(driver.duplex_worker._plan(commands, smoke), ([0, 0], count))
                self.assertEqual(commands[0][2:], commands[1][2:])
                self.assertEqual(commands[0][commands[0].index('--seed')+1], str(seed))
                for c in commands:
                    self.assertEqual(c[c.index('--ppo-no-prefill')+1:],
                                     ['--queued-ppo'] if smoke else ['--ordered-actor', '--queued-ppo'])
                with self.assertRaisesRegex(ValueError, 'commands'):
                    driver.duplex_worker._plan([commands[0], commands[1][:-1]], smoke)
                if smoke:
                    a, b = [queue.read(Path(c[0]))['rounds'] for c in commands]
                    self.assertEqual(a[0], b[0])
                    for x, y in zip(a[1:], b[1:], strict=True):
                        self.assertEqual(x['pairs'][0][0], y['pairs'][0][0])
                        self.assertNotEqual(x['pairs'][0][1], y['pairs'][0][1])
                        self.assertEqual(x['pairs'][1], y['pairs'][1])
                else:
                    self.assertEqual(queue.read(root/'experiment.json')['workloads'], pinned)
                raise Stop

            with (patch.dict(sys.modules, inputs), patch.object(pair, 'WORKLOADS', pinned),
                  patch.object(pair, 'arguments', return_value=args),
                  patch.object(curve.driver, 'subprocess', SimpleNamespace(check_output=generated)),
                  patch.object(driver.duplex_worker, 'run', side_effect=inspect)):
                with self.assertRaises(Stop):
                    pair.main(cmd)
                with self.assertRaisesRegex(ValueError, 'stock rotation'):
                    pair.schedules(name, stock+b' ', smoke)
            generated.assert_called_once()
            request, = generated.call_args.args
            self.assertEqual(request[request.index('--seed')+1], name+'-0')
            self.assertEqual(request[request.index('--rounds')+1], '40')
            self.assertEqual(trial.registration_rounds.call_count, 2)

    def test_opening_compares_tensors_not_archive_bytes_and_rechecks_on_resume(self):
        cmd = argv('pairing-b', True)
        root = Path(cmd[1])
        root.mkdir()
        queue.receipt(root/'queue.json', dict(args=cmd[1:]))
        os.environ['TRACE7_WINDOW_JOB_SHA256'] = sha256(pair.encode(pair.job(cmd))).hexdigest()
        with patch.object(driver, '_command', pair.command):
            commands = [driver._smoke_command(root, i, 709, Path(cmd[-2]), True) for i in (0, 1)]
        run = dict(script=str(HERE/'native.py'), commands=commands, starts=[0, 0], smoke=True)
        queue.receipt(Path('run.json'), run)

        def worker(folder, slot):
            lane = root/f'lane{slot}'
            lane.mkdir()
            raw = ('different metadata '+str(slot)).encode()
            (lane/'0000.pt').write_bytes(raw)
            queue.receipt(lane/'0000.ready.json', marker(raw))

        with (patch.object(queue, 'digest', side_effect=lambda p: pair.SCRIPTS[p.name]),
              patch.object(integrated_evidence, '_tensors', return_value='b'*64),
              patch.object(ordered_actor, 'verify', return_value=None) as actor,
              patch.object(ordered_submit, 'verify') as submit,
              patch.object(pair.window_worker, 'child', side_effect=worker) as child):
            pair.child(Path('.'), 0)
            pair.child(Path('.'), 1)
            saved = root/'lane1'/'0000.ready.json'
            row = queue.read(saved)
            self.assertEqual(row['opening_tensors'], 'b'*64)
            self.assertNotEqual(queue.read(root/'lane0'/'0000.ready.json')['files'], row['files'])
            queue.receipt(Path('run.json'), dict(run, starts=[1, 1]))
            child.side_effect = None
            pair.child(Path('.'), 1)
            submit.assert_called_once_with(row['log'], True)
            actor.assert_called_once_with(row['log'], False)
            (root/'lane1'/'0000.pt').unlink()  # sparse E449 prefix, authenticated by window_worker
            pair.child(Path('.'), 1)
            for key, value in [('opening_tensors', 'a'*64), ('shuffle', {}), ('cpu', [0]), ('cuda', [0])]:
                queue.receipt(saved, dict(row, **{key: value}))
                with self.assertRaisesRegex(ValueError, 'opening update'):
                    pair.child(Path('.'), 1)
            for index in (-2, -3):
                altered = list(row['log'])
                altered[index] = dict(ppo={'loss': 0})
                queue.receipt(saved, dict(row, log=altered))
                with self.assertRaisesRegex(ValueError, 'opening update'):
                    pair.child(Path('.'), 1)
            commands[1].pop()
            queue.receipt(Path('run.json'), run)
            with self.assertRaisesRegex(ValueError, 'command'):
                pair.child(Path('.'), 1)
            self.assertEqual(child.call_count, 4)

    def test_actor_graph_counters_restart_only_at_new_segments(self):
        lane = Path('lane0')
        lane.mkdir()
        for i, start in enumerate((2132.75, 2132.75, 827.125)):
            queue.receipt(lane/f'{i:04d}.ready.json', dict(segment=start, log=[i],
                          **({} if i else {'opening_tensors': 'a'*64})))
        counts = [[0]*3, [2, 1, 0], [0]*3]

        def proof(log, enabled):
            return dict(before=counts[log[0]], frames=[2, 1, 0])

        with patch.object(ordered_actor, 'verify', side_effect=proof), patch.object(ordered_submit, 'verify'):
            pair._check(lane, 3, False)
            counts[2] = [4, 2, 0]
            with self.assertRaisesRegex(ValueError, 'actor counters'):
                pair._check(lane, 3, False)
            counts[2] = [0]*3
            queue.receipt(lane/'0003.ready.json', dict(segment=2132.75, log=[3]))
            with self.assertRaisesRegex(ValueError, 'graph segment'):
                pair._check(lane, 4, False)


if __name__ == '__main__':
    unittest.main()
