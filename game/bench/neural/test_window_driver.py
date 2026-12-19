"""Exercise dual authenticated recovery without loading policies or launching workers."""
from contextlib import chdir
from hashlib import sha256
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import checkpoint_window as window
import queue_window_curve as driver
from queue_window_curve import curve, duplex_worker, encode, queue, window_worker
import window_plan as plan


class WindowDriverTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(tempfile.TemporaryDirectory())))
        self.root = Path('.neural/window-a')
        self.root.parent.mkdir()
        source = [dict(args=[plan.prior.PREFIX+'native_trial.py', '.neural/'+k, '--ordered-curve',
                             '40', '--scratch', 'scratch.pt', '--past', 'past.pt', '--exe', plan.prior.EXE])
                  for k in plan.prior.SEEDS]
        self.a, self.b = plan.jobs(source)
        self.job_hash = sha256(encode(self.a)).hexdigest()

    def test_pilot_runs_four_rounds_per_seed_and_preserves_job(self):
        self.assertEqual((self.a['name'], self.b['name']), ('window-a', 'window-b'))
        self.assertEqual(driver.job(self.a['args']), self.a)
        argv = [*self.a['args'][:-1], 'local/sim.exe', '--smoke']
        self.assertEqual(driver.job(argv)['args'], argv[:-1])
        for p in map(Path, argv[5:10:2]):
            p.parent.mkdir(exist_ok=True)
            p.write_bytes(b'local')
        base = dict(cardIds=[])

        def registrations(raw, cfg, cards):
            self.assertEqual((cfg.slots, cfg.iterations, cfg.smoke), (2, 4, True))
            return raw, [dict(games=2)]*4

        torch = SimpleNamespace(__version__='fake', set_num_threads=lambda _: None)
        trial = SimpleNamespace(torch=torch, schema=lambda *_: base, transfer=None, ARMS={'v9-pass': 'pass'},
                                sim_command=lambda _: ['bun', 'sim'], SCRIPT=Path('sim.ts'),
                                registration_rounds=registrations)
        inputs = dict(native_trial=trial, torch=torch, numpy=SimpleNamespace(__version__='fake'),
                      horizon_inputs=SimpleNamespace(transfer=lambda _, path, *a: path.write_bytes(b'compact')))
        with patch.object(queue, 'digest', side_effect=lambda p: driver.SCRIPTS[p.name]):
            args = driver.arguments(argv)

        class Stop(Exception):
            pass

        def inspect(script, commands, *, smoke, timeout):
            self.assertEqual(duplex_worker.__file__, window_worker.__file__)
            self.assertEqual(queue.read(self.root/'queue.json')['args'], argv[1:])
            self.assertEqual(duplex_worker._plan(commands, smoke), ([0, 0], 4))
            for cmd, seed in zip(commands, (619, 631), strict=True):
                self.assertEqual(cmd[cmd.index('--iterations')+1], '4')
                self.assertEqual(cmd[cmd.index('--seed')+1], str(seed))
                self.assertIn('--overlap-credit', cmd)
                self.assertEqual(cmd[-1], '--ppo-no-prefill')
            with self.assertRaises(ValueError):
                duplex_worker._plan(commands[::-1], smoke)
            (self.root/'lane1').mkdir()
            (self.root/'lane1/0000.ready.json').touch()
            with self.assertRaisesRegex(ValueError, 'order'):
                duplex_worker._plan(commands, smoke)
            raise Stop

        with (patch.dict(sys.modules, inputs), patch.object(sys, 'path', list(sys.path)),
              patch.object(driver, 'arguments', return_value=args),
              patch.object(curve.driver.subprocess, 'check_output', side_effect=[b'a', b'b']),
              patch.object(duplex_worker, 'run', side_effect=inspect), self.assertRaises(Stop)):
            driver.main(argv)

    def snapshot(self, count, rounds=4, mid=1, terminal=False):
        self.root.mkdir()
        (self.root/'scratch.pt').write_bytes(b'initial')
        for n in range(count):
            lane = self.root/f'lane{n%2}'
            lane.mkdir(exist_ok=True)
            (lane/'args.json').write_bytes(b'{}')
            base = lane/f'{n//2:04d}'
            for suffix in ('.json', '.choices.json', '.audit.json', '.pt'):
                base.with_suffix(suffix).write_bytes(str(n).encode())
            files = queue.artifacts(lane, n//2) | {'args.json': window.digest(lane/'args.json')}
            marker = dict(identity=n%2, files=files, log=[dict(iteration=n//2), dict(total_s=1)])
            base.with_suffix('.ready.json').write_bytes(encode(marker))
        doc = window.committed(self.root, count, rounds=rounds, mid=mid)
        for path in doc['omitted']:
            (self.root/path).unlink()
        raw = encode(dict(doc, version=2, job_sha256=self.job_hash, terminal=terminal))
        (self.root/'window.json').write_bytes(raw)
        return sha256(raw).hexdigest()

    def test_odd_restore_rechecks_both_lanes_and_omitted_evidence(self):
        pin = self.snapshot(5)
        info = dict(starts=[3, 2], rounds=4, smoke=True,
                    commands=[['file', str(self.root/f'lane{i}')] for i in (0, 1)])
        queue.receipt(Path('run.json'), info)
        artifacts = queue.artifacts

        def catalogue_files(folder, i):
            return artifacts(folder, i) | {'args.json': window.digest(folder/'args.json')}

        def check(folder, slot):
            return queue.prefix(self.root/f'lane{slot}', slot, 4)

        with (patch.dict(driver.os.environ, TRACE7_WINDOW_SHA256=pin, TRACE7_WINDOW_JOB_SHA256=self.job_hash),
              patch.object(queue, 'artifacts', catalogue_files), patch.object(duplex_worker, '_child', check)):
            self.assertEqual([len(window_worker.child(Path('.'), i)) for i in (0, 1)], [3, 2])
            (self.root/'lane0/0001.audit.json').write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'iteration evidence'):
                window_worker.child(Path('.'), 0)

    def test_eighty_markers_before_panels_and_no_extra_commits(self):
        pin = self.snapshot(80, 40, 16)
        (self.root/'direct').mkdir()
        (self.root/'direct/panel.ready.json').touch()
        record = window_worker.restored(self.root, pin, self.job_hash, rounds=40, mid=16)
        self.assertEqual(len(record['omitted']), 76)
        for invalid, job in ((None, self.job_hash), ('0'*64, self.job_hash), (pin, sha256(encode(self.b)).hexdigest())):
            with self.assertRaises(ValueError):
                window_worker.restored(self.root, invalid, job, rounds=40, mid=16)
        (self.root/'lane0/0040.ready.json').touch()
        with self.assertRaisesRegex(ValueError, 'markers'):
            window_worker.restored(self.root, pin, self.job_hash, rounds=40, mid=16)

    def test_cannot_resume_terminal_even_with_matching_digest(self):
        pin = self.snapshot(8, terminal=True)
        with self.assertRaisesRegex(ValueError, 'terminal'):
            window_worker.restored(self.root, pin, self.job_hash, rounds=4, mid=1)


if __name__ == '__main__':
    unittest.main()
