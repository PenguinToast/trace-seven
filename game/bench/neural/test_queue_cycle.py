"""CPU gate, recovery and identity checks for the two E372 plans."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker as worker
import queue_cycle as cycle
import queue_duplex as driver
import queue_native as queue


class Cycle(unittest.TestCase):
    def setUp(self):
        work = Path(self.enterContext(TemporaryDirectory()))
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(work)
        self.root = Path('.neural/duplex-a')
        self.args = ['native_trial.py', str(self.root), '--duplex', '--cycle', 'serial',
                     '--scratch', 'parent.pt', '--exe', 'sim', '--smoke']

    def test_crossover_keeps_each_workload_and_rejects_ambiguous_dispatch(self):
        import cloud_queue
        import cycle_plan

        source = [dict(name=name, args=['bench/neural/native_trial.py', '.neural/'+name,
                                        '--duplex', '--scratch', 'parent.pt', '--exe', 'sim'],
                       outputs=['.neural/'+name]) for name in driver.SEEDS]
        a, b = (cycle_plan.jobs(i, source) for i in (0, 1))
        for slot, (job, first, second) in enumerate(zip(source, a, b, strict=True)):
            self.assertEqual(cloud_queue.harness_for(job), 'queue_duplex.py')
            for i, trial in enumerate((first, second)):
                self.assertEqual(cloud_queue.harness_for(trial), 'queue_cycle.py')
                args = trial['args']
                self.assertEqual(args[3:5], ['--cycle', cycle.MODES[slot ^ i]])
                self.assertEqual(dict(trial, args=args[:3]+args[5:]), job)
                for invalid in (args+args[3:5], args[:4]+['other']+args[5:], args[:3]+args[5:]+args[3:5]):
                    with self.assertRaisesRegex(ValueError, 'matched duplex'):
                        cloud_queue.harness_for(dict(trial, args=invalid))
        with self.assertRaises(ValueError):
            cycle_plan.jobs(1, source[::-1])

    def test_mode_is_required_and_only_the_original_options_reach_e348(self):
        def launch(argv):
            self.assertEqual(argv, self.args[:3] + self.args[5:])
            self.assertEqual(worker.__file__, cycle.__file__)
            self.assertEqual(os.environ[cycle.ENV], 'serial')
            if not self.root.exists():
                self.root.mkdir(parents=True)
                queue.receipt(self.root/'queue.json', dict(args=argv[1:]))
            self.assertEqual(queue.read(self.root/'cycle.json'), dict(cycle='serial'))

        original = worker.__file__
        with patch.object(driver, 'main', side_effect=launch) as entry:
            for bad in (self.args[:3] + self.args[5:], self.args + ['--serial'],
                        self.args[:4] + ['wrong'] + self.args[5:], self.args + ['--cycle', 'overlap']):
                with self.assertRaises(ValueError):
                    cycle.main(bad)
            entry.assert_not_called()
            cycle.main(self.args)
            cycle.main(self.args)
            self.assertEqual(worker.__file__, original)
            for mode in ('overlap', 'serial'):
                if mode == 'serial':
                    (self.root/'cycle.json').rename(self.root/'misplaced')
                with self.assertRaisesRegex(ValueError, 'cycle'):
                    cycle.main(self.args[:4] + [mode] + self.args[5:])
            self.assertEqual(entry.call_count, 2)

    def test_only_rollout_barrier_changes_including_one_ahead_resume(self):
        for mode in cycle.MODES:
            for starts, slot in (([0, 0], 1), ([1, 0], 0)):
                with self.subTest(mode=mode, starts=starts), TemporaryDirectory() as tmp:
                    folder = Path(tmp)
                    cls = cycle._SavedGate if mode == 'serial' else worker._Gate
                    gate = cls(folder, slot, starts, False, time.monotonic()-1, None)
                    prior = gate.index - 1
                    gate.signal('checked-0')
                    gate.wait('checked-0')
                    gate.signal(f'collected-{prior}')
                    if mode == 'serial':
                        with self.assertRaises(TimeoutError):
                            gate.event('rollout')
                    else:
                        gate.event('rollout')
                        gate.event('collected')
                        with self.assertRaises(TimeoutError):
                            gate.event('learning')
                    gate.signal(f'saved-{prior}')
                    for phase in worker.PHASES[gate.step:]:
                        gate.event(phase)
                    self.assertTrue((folder/f'saved-{prior+1}').exists())

    def test_serial_publication_rejects_even_unreported_overlap(self):
        def launch(argv):
            self.root.mkdir(parents=True)
            queue.receipt(self.root/'queue.json', dict(args=argv[1:]))
            queue.receipt(self.root/'study.json', dict(clock=clock))

        # Recovered segment starts on lane1. Chronological order matters
        # even when the reported overlap_s has been rounded to zero.
        def run(index, start, end):
            return dict(events=[dict(index=index, event=e, clock=t)
                                for e, t in [('rollout', start), ('saved', end)]])

        clock = dict(mode='overlap', overlap_s=0., runs=[run(2, 3, 5), run(1, 1, 4)])
        with patch.object(driver, 'main', side_effect=launch), self.assertRaisesRegex(ValueError, 'Overlapping'):
            cycle.main(self.args)
        self.assertFalse((self.root/'study.json').exists())
        clock['runs'][0] = run(2, 4, 5)
        cycle._check_clock(clock, 'serial')
        clock['overlap_s'] = .1
        with self.assertRaises(ValueError):
            cycle._check_clock(clock, 'serial')

    def test_interrupted_serial_and_overlap_retain_identical_ppo_and_replay(self):
        import native
        import native_audit
        import test_duplex_worker
        import test_queue_native

        fixture = test_queue_native.QueueNativeTest()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        self.enterContext(redirect_stdout(StringIO()))
        audit = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        audit.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]
        script = Path(native.__file__)
        self.enterContext(patch.object(driver, 'WORKER', queue.digest(script)))
        commands = test_duplex_worker.commands(self.root)
        data = queue.read(fixture.root/'workload.json')
        marks = []
        for mode in ('overlap', 'serial'):
            self.root.mkdir(parents=True)
            queue.receipt(self.root/'cycle.json', dict(cycle=mode))
            queue.receipt(self.root/'experiment.json', {})
            shutil.copyfile(fixture.root/'scratch.pt', self.root/'scratch.pt')
            queue.receipt(Path(commands[0][0]), dict(rounds=data['rounds'][:2]))

            def launch(name, starts):
                folder = Path(name)
                folder.mkdir()
                info = dict(script=str(script), commands=commands, smoke=True, rounds=2, starts=starts,
                            start=time.monotonic(), deadline=time.monotonic()+10, serial=False)
                (folder/'run.json').write_text(json.dumps(info))
                # Substitute only the sibling's signals and simulator. The
                # real learner restores AdamW, RNG and the committed prefix.
                for gate in ('checked-1', 'collected-1', 'saved-1'):
                    (folder/gate).touch()
                with patch.dict(os.environ, {cycle.ENV: mode}):
                    cycle.main([str(folder), '0'])

            if mode == 'serial':
                receipt = queue.receipt

                def stop(path, row):
                    receipt(path, row)
                    raise InterruptedError()

                with patch.object(queue, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
                    launch('interrupted', [0, 0])
                self.assertFalse(Path('interrupted/saved-0').exists())
                launch(mode, [1, 0])
            else:
                launch(mode, [0, 0])
            marks.append([queue.read(self.root/f'lane0/{i:04d}.ready.json') for i in range(2)])
            self.root.rename(mode+'-done')
        self.assertEqual(fixture.seen[:2], fixture.seen[2:])
        for i, (a, b) in enumerate(zip(*marks, strict=True)):
            for key in ('identity', 'shuffle', 'cpu'):
                self.assertEqual(a[key], b[key])
            # Native audit artifacts include scheduling-dependent wall times.
            # Validate each marker hash first, then compare all other fields
            # including the ordered per-game TS digests and repair indices.
            evidence = []
            for mode, record in (('overlap', a), ('serial', b)):
                path = Path(mode+'-done')/'lane0'/f'{i:04d}.audit.json'
                self.assertEqual(queue.digest(path), record['files'].pop('.audit.json'))
                report = queue.read(path)
                for timer in ('native_s', 'recovery_s', 'audit_s'):
                    report.pop(timer)
                evidence.append(report)
            self.assertEqual(*evidence)
            self.assertEqual(a['files'], b['files'])  # Includes .pt, args, choices and workload.
            self.assertEqual([r['ppo'] for r in a['log'] if 'ppo' in r],
                             [r['ppo'] for r in b['log'] if 'ppo' in r])


if __name__ == '__main__':
    unittest.main()
