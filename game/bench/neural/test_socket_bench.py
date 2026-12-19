"""E331 isolated simulator transport, lifetime and measurement contracts."""
from contextlib import redirect_stdout
from copy import deepcopy
import io
import json
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import socket_bench as worker
from actor_meter import COUNTS, TIMERS


def records(mode):
    rows = []
    for i in range(2):
        stats = dict.fromkeys(TIMERS, .125)
        stats.update(batches=1, neural_steps=3, upload_bytes=600, readback_bytes=240)
        rows.extend([
            dict(referee='audit_fast.ts', script_sha256='ef'*32),
            dict(shadow_transport=mode, round=i, requested=worker.SNDBUF if mode == 'socket' else 0,
                 effective=425984 if mode == 'socket' else 0),
            dict(arena=stats),
            dict(actor=dict(mode='stock', dispatch=f'{i:064x}',
                            bands=dict(first_or_capture=dict(stats, captures=0)))),
            dict(graphs=0, replays=0, dynamic=i+1, oom=0),
            dict(iteration=i), dict(ppo_prefill=False), dict(ppo={}),
            dict(ppo_prefill=False), dict(ppo={}),
            dict(total_s=9, early_credit_s=1, credit_s=1, reused_credit=True),
        ])
    return rows


class SocketBenchTest(unittest.TestCase):
    def setUp(self):
        self.args = SimpleNamespace(exe='native-sim', output=Path('run'), iterations=2)
        self.pipes = dict(stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.primary = [self.args.exe, 'shadow-policy', self.args.output / '0000.json']

    def test_only_ordinal_shadow_may_change_transport(self):
        native = SimpleNamespace(subprocess=subprocess)
        retry = ['bun', 'policy.ts', Path('0000.retry.json')]
        original = subprocess.Popen
        launches = io.StringIO()

        def play(mode, args):
            self.assertEqual(mode, 'referee')
            self.assertIs(args, self.args)
            with patch.object(subprocess, 'Popen') as popen:
                native.subprocess.Popen(self.primary, **self.pipes)
                native.subprocess.Popen(retry, **self.pipes)
                popen.assert_called_once_with(retry, **self.pipes)
                with self.assertRaises(ValueError):
                    native.subprocess.Popen(self.primary, **self.pipes)
                cmd = [*self.primary[:2], args.output / '0001.json']
                with self.assertRaises(ValueError):
                    native.subprocess.Popen(cmd, **self.pipes, text=True)
                native.subprocess.Popen(cmd, **self.pipes)
            self.assertIs(subprocess.Popen, original)

        with (patch.dict(sys.modules, native=native), redirect_stdout(launches),
              patch.object(worker, '_socket_process', return_value=(Mock(), 425984)) as pair,
              patch.object(worker.referee_bench, 'run', side_effect=play)):
            worker.run('socket', self.args)
        self.assertIs(native.subprocess, subprocess)
        self.assertEqual(pair.call_count, 2)
        self.assertEqual([json.loads(line) for line in launches.getvalue().splitlines()],
                         [row for row in records('socket') if 'shadow_transport' in row])

    def test_no_silent_fallback_and_patch_restored_on_error(self):
        native = SimpleNamespace(subprocess=subprocess)

        def one(*args):
            native.subprocess.Popen(self.primary, **self.pipes)

        with (patch.dict(sys.modules, native=native), redirect_stdout(io.StringIO()),
              patch.object(worker.referee_bench, 'run', side_effect=one),
              patch.object(worker, '_socket_process', side_effect=OSError('pair')),
              patch.object(subprocess, 'Popen') as launch):
            with self.assertRaises(OSError):
                worker.run('socket', self.args)
            launch.assert_not_called()
            self.assertIs(native.subprocess, subprocess)
            with self.assertRaisesRegex(RuntimeError, 'Missing primary'):
                worker.run('no-prefill', self.args)
            launch.assert_called_once_with(self.primary, **self.pipes)
            self.assertIs(native.subprocess, subprocess)

    def test_evidence_for_both_orders_and_each_treatment(self):
        pipe, sock = [worker.evidence(records(m), m, 2, True) for m in worker.MODES]
        worker.compare(pipe, sock)
        worker.compare(sock, pipe)
        self.assertEqual(sock['socket_effective'], [425984, 425984])
        self.assertEqual(pipe['socket_effective'], [0, 0])
        for key in COUNTS:
            changed = deepcopy(sock)
            changed['actor']['bands']['first_or_capture'][key] += 1
            with self.assertRaises(ValueError):
                worker.compare(pipe, changed)
        for change in (dict(graph_activity=[]), dict(referee_sha256='aa'*32),
                       dict(reused_rounds=1), dict(socket_stdout=False), dict(shadow_starts=1)):
            with self.assertRaises(ValueError):
                worker.compare(pipe, dict(sock, **change))

    def test_reject_wrong_referee_and_misplaced_forged_missing_starts(self):
        rows = records('socket')
        first = rows[1]
        for change in (dict(round=False), dict(round=1), dict(requested=4096),
                       dict(effective=0), dict(effective=True), dict(effective=1 << 22),
                       dict(shadow_transport='no-prefill'), dict(extra=True)):
            with self.assertRaises(ValueError):
                worker.evidence([rows[0], dict(first, **change), *rows[2:]], 'socket', 2, True)
        for changed in (rows[1:], rows[:1]+rows[2:], rows[:2]+rows[1:],
                        [first, rows[0], *rows[2:]], [dict(rows[0], referee='audit.ts'), *rows[1:]]):
            with self.assertRaises(ValueError):
                worker.evidence(changed, 'socket', 2, True)

    @unittest.skipUnless(sys.platform == 'linux', 'Linux anonymous socket contract')
    def test_live_pair_drains_large_frame_eof_and_failed_launch_without_leaks(self):
        fds = Path('/proc/self/fd')
        before = len(list(fds.iterdir()))
        cmd = [sys.executable, '-IB', '-c',
               'import sys; data=sys.stdin.buffer.read(); sys.stdout.buffer.write(data*(1<<20))']
        proc, effective = worker._socket_process(cmd)
        with proc:
            self.assertGreater(effective, 0)
            proc.stdin.write(b'frame')
            proc.stdin.close()
            self.assertEqual(proc.stdout.read(), b'frame'*(1 << 20))
            self.assertEqual(proc.wait(timeout=5), 0)
        with self.assertRaises(FileNotFoundError):
            worker._socket_process(['/not-a-simulator/no-such-exe'])
        self.assertEqual(len(list(fds.iterdir())), before)


if __name__ == '__main__':
    unittest.main()
