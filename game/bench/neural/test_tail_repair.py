"""Synthetic worker calls and receipts. No simulator, checkpoint or device loads."""
from contextlib import chdir, redirect_stderr
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_tail
import tail_repair as repair


ARGS = [repair.WORKER.with_name('native_trial.py').as_posix(), '.neural/tail-b', '--window-curve', '40',
        '--scratch', '.neural/long-f/horizon-scratch.pt', '--past', '.neural/long-d/horizon-past.pt',
        '--exe', '.neural/progress-e459']


class RepairTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.dict(os.environ))
        self.enterContext(patch.object(sys, 'path', list(sys.path)))
        self.enterContext(patch.dict(repair.REPAIR))
        os.environ.pop('TRACE7_WINDOW_SHA256', None)
        for slot, count in enumerate((19, 18)):
            lane = repair.ROOT/f'lane{slot}'
            lane.mkdir(parents=True)
            for i in range(count):
                (lane/f'{i:04d}.ready.json').write_text('{}')
                (lane/f'{i:04d}.pt').write_bytes(b'placeholder')
        self.spec = dict(seed='tail-b-0/19/0', games=432)
        self.answers = [[i % 3, 2] for i in range(432)]
        repair.FAILED.write_bytes(json.dumps(self.answers).encode())
        repair.ROUND.write_bytes(json.dumps(self.spec).encode())
        repair.ORIGINAL.write_bytes(b'old')
        repair.EXE.write_bytes(b'new')
        repair.REPORT.parent.mkdir()
        repair.REPAIR.update(previous=repair.digest(repair.PREVIOUS), workload=repair.digest(repair.ROUND),
                             failed=repair.digest(repair.FAILED), original=repair.digest(repair.ORIGINAL),
                             replacement=repair.digest(repair.EXE), sources='a'*64, prefix_choices=864)
        queue_tail.queue.receipt(repair.ROOT/'queue.json', dict(args=ARGS[1:]))
        self.called = []
        self.trace = [x+[3] for x in self.answers]

    def play(self, *, simulator):
        self.called.append(simulator.exe)
        simulator.trace = self.trace
        return 'result'

    def launch(self, *, suffix='.provisional.json', repeat=False):
        arena = SimpleNamespace(play=self.play)
        original = repair.ROUND.read_bytes()
        repair.FAILED.rename(repair.FAILED.with_suffix('.json.partial'))
        repair.ROUND.rename(repair.ROUND.with_suffix('.json.partial'))
        repair.ROUND.write_bytes(original)
        sim = SimpleNamespace(workload=repair.ROUND, spec=self.spec, reference=False,
                              shadow=True, retry=None, audit=object(), exe=repair.ORIGINAL,
                              save_failure=True, defer_hashes=True)

        def child(folder, slot):
            self.assertEqual(slot, 0)
            for path in (repair.ROOT/'lane1/0019.json', repair.ROOT/'lane0/0020.json'):
                arena.play(simulator=SimpleNamespace(workload=path, exe=repair.ORIGINAL))
            self.assertEqual(arena.play(simulator=sim), 'result')
            self.assertEqual(sim.exe, repair.ORIGINAL)
            if repeat:
                arena.play(simulator=sim)
            arena.play(simulator=SimpleNamespace(workload=repair.ROUND, reference=True,
                                                 exe=repair.ORIGINAL))
            primary = json.dumps(sim.trace).encode()
            self.files = {'lane0/0019'+suffix: primary, 'lane0/0018.ready.json': repair.PREVIOUS.read_bytes()}
            files = {'.json': repair.REPAIR['workload'], suffix: sha256(primary).hexdigest()}
            if suffix != '.choices.json':
                files['.choices.json'] = 'e'*64
            queue_tail.queue.receipt(repair.MARKER, dict(files=files, log=[
                dict(verified=432), dict(iteration=19), dict(tail_policy=True)]))
            self.files['lane0/0019.ready.json'] = repair.MARKER.read_bytes()

        with (patch.object(queue_tail, 'child', child), repair.REPORT.open('w') as out, redirect_stderr(out)):
            repair.recover(queue_tail, arena, Path('folder'))

    def test_exact_local_resume_replaces_one_primary_and_authenticates_outside_log(self):
        original = queue_tail.__file__

        def run(argv):
            self.assertEqual(queue_tail.__file__, repair.__file__)
            self.assertEqual(argv, ARGS)
            self.launch()

        with patch.object(queue_tail, 'main', run):
            repair.main(ARGS)
            with self.assertRaises(ValueError):
                repair.main(ARGS)
        self.assertEqual(queue_tail.__file__, original)
        self.assertEqual(self.called, [repair.ORIGINAL, repair.ORIGINAL, repair.EXE, repair.ORIGINAL])
        self.assertFalse(repair.RECORD.is_relative_to(repair.ROOT))
        with tarfile.open('check.tar.gz', 'w:gz') as out:
            out.add(repair.REPORT)
        self.assertEqual(repair.verify_archive('check.tar.gz', self.files),
                         json.loads(repair.RECORD.read_bytes()))
        self.files['lane0/0019.provisional.json'] = b'changed'
        with self.assertRaisesRegex(ValueError, 'reroll'):
            repair.verify_archive('check.tar.gz', self.files)

    def test_verify_rejects_unbound_reports_and_changed_marker(self):
        self.launch(suffix='.choices.json')
        raw = repair.MARKER.read_bytes()
        log = repair.REPORT.read_bytes()
        self.assertEqual(repair.verify(log, raw)['marker_sha256'], sha256(raw).hexdigest())
        for altered, marker in ((b'', raw), (log+log, raw), (log, raw+b' ')):
            with self.assertRaisesRegex(ValueError, 'announcement'):
                repair.verify(altered, marker)

    def test_prefix_drift_on_last_deal_stops_before_publish(self):
        self.trace[-1][1] += 1
        with self.assertRaisesRegex(ValueError, 'deal 431'):
            self.launch()
        self.assertFalse(repair.MARKER.exists())
        self.assertFalse(repair.RECORD.exists())

    def test_only_one_shadow_invocation(self):
        with self.assertRaisesRegex(ValueError, 'shadow invocation'):
            self.launch(repeat=True)
        self.assertEqual(self.called.count(repair.EXE), 1)
        self.assertFalse(repair.MARKER.exists())

    def test_rejects_changed_argv_nonphysical_prefix_and_wrong_binary(self):
        with patch.object(queue_tail, 'main') as run:
            for cmd in (ARGS+['--smoke'], [*ARGS[:-1], repair.EXE.as_posix()]):
                with self.assertRaises(ValueError):
                    repair.main(cmd)
            with patch.dict(os.environ, TRACE7_WINDOW_SHA256='a'*64), self.assertRaises(ValueError):
                repair.main(ARGS)
            with patch.dict(repair.REPAIR, replacement='1'*64), self.assertRaises(ValueError):
                repair.main(ARGS)
            (repair.ROOT/'lane1/0002.pt').unlink()
            with self.assertRaisesRegex(ValueError, '37 physical'):
                repair.main(ARGS)
            run.assert_not_called()

    def test_lane1_must_enter_original_worker_and_only_on_correct_starts(self):
        os.environ['TRACE7_WINDOW_JOB_SHA256'] = repair.REPAIR['job_sha256']
        info = dict(script=repair.WORKER.as_posix(), starts=[19, 18], rounds=40, smoke=False, serial=False)
        with patch.object(queue_tail, 'child') as child:
            queue_tail.queue.receipt(Path('run.json'), info)
            repair.main(['.', '1'])
            child.assert_called_once_with(Path('.'), 1)
            queue_tail.queue.receipt(Path('run.json'), dict(info, starts=[19, 19]))
            with self.assertRaisesRegex(ValueError, 'child'):
                repair.main(['.', '1'])


if __name__ == '__main__':
    unittest.main()
