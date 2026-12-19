"""E558. Attribute only measured runnable time inside a single worker phase."""
from contextlib import ExitStack
import json
from pathlib import Path
from secrets import token_hex
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import submit_wait


class Scheduler(unittest.TestCase):
    @unittest.skipUnless(sys.platform == 'linux', 'Linux procfs counters')
    def test_four_workers_on_real_procfs(self):
        with ExitStack() as stack:
            dirs = []
            for _ in range(2):
                cwd = Path('/tmp')/('trace7-'+token_hex(12))
                cwd.mkdir(mode=0o700)
                stack.callback(cwd.rmdir)
                dirs.append(str(cwd))
                gate = stack.enter_context(TemporaryDirectory(dir='/tmp', prefix='duplex-'))
                for lane, event in enumerate(('rollout', 'learning')):
                    mark = json.dumps(dict(event=event, index=lane))+'\n'
                    (Path(gate)/f'{lane}.jsonl').write_text(mark)
                    proc = stack.enter_context(subprocess.Popen(
                        [sys.executable, '-IB', '-c', 'import time;time.sleep(30)', 'queue_peer.py', gate, str(lane)],
                        cwd=cwd))
                    stack.callback(proc.terminate)
            report = submit_wait.report(submit_wait.sample(dirs, 5))
            self.assertEqual(report['rollout_main']['intervals'], 10)
            self.assertEqual(report['learning_main']['intervals'], 10)

    def test_only_complete_gates_and_live_threads(self):
        rows = {}
        for slot in ('0-0', '0-1', '1-0', '1-1'):
            phases = [('rollout', 0), ('rollout', 0), ('collected', 0), ('learning', 0),
                      ('learning', 0), ('learning', 2)]
            rows[slot] = [[i*10**9, gate, {'1': ['main', i*500000000, i*20000000, i*6]}]
                          for i, gate in enumerate(phases)]
            for i in (3, 4):
                rows[slot][i][-1]['2'] = ['autograd', i*200000000, i*50000000, i]
            rows[slot][4][-1]['3'] = ['autograd', 10000000, 5000000, 2]
        measures = submit_wait.report(submit_wait.summarize(rows, 5))
        self.assertEqual(measures['learning_main'], measures['rollout_main'])
        self.assertEqual(measures['learning_main']['intervals'], 4)
        self.assertEqual(measures['learning_main']['runnable_pct'], 2.)
        self.assertEqual(measures['learning_autograd']['cpu_pct'], 20.)
        self.assertEqual(measures['learning_autograd']['runnable_pct'], 5.)
        self.assertNotIn('rollout_autograd', measures)

    def test_reset_or_missing_learner(self):
        rows = {'0-0': [[0, ['learning', 2], {'9': ['main', 11, 2, 1]}],
                        [500, ['learning', 2], {'9': ['main', 10, 2, 2]}]]}
        with self.assertRaises(ValueError):
            submit_wait.summarize(rows, 1)
        with self.assertRaises(ValueError):
            submit_wait.report(submit_wait.summarize({}, 75))


if __name__ == '__main__':
    unittest.main()
