"""The optional routed handoff must never run on a busy or changed worker."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import routed_handoff as trial


class TestHandoff(unittest.TestCase):
    def test_skip_active_changed_or_low_space(self):
        cmd = shlex.split(trial.command(['a', 'b']))
        script = cmd[cmd.index('-c')+1]
        raw = b'trial'
        for rows, space, cause in [('a,0,0\nb,0,5', 10**10, 'device unavailable'),
                                   ('a,256,0\nb,0,0', 10**10, 'device unavailable'),
                                   ('b,0,0\nz,0,0', 10**10, 'device unavailable'),
                                   ('b,0,0\na,0,0', 500, 'low space')]:
            buf = io.StringIO()
            with (redirect_stdout(buf), patch('subprocess.check_output', return_value=rows),
                  patch('subprocess.run', side_effect=AssertionError('unexpected GPU use')),
                  patch('shutil.disk_usage', return_value=SimpleNamespace(free=space)),
                  patch.object(sys, 'stdin', SimpleNamespace(buffer=io.BytesIO(raw))),
                  patch.object(sys, 'argv', ['-', trial.sha256(raw).hexdigest(), *cmd[-2:]])):
                exec(script, {})
            self.assertEqual(trial.summary(trial.response(buf.getvalue().encode())), {'skipped': cause})

    def test_numbered_progress_while_one_device_is_slow(self):
        cmd = shlex.split(trial.command(['a', 'b']))
        raw, output = b'fixture', io.StringIO()
        results = {name: dict(failed=i, reason='diagnostic') for i, name in enumerate(trial.SCHEDULE, 1)}
        futures = [Mock() for _ in results]
        for task, result in zip(futures, results.values(), strict=True):
            task.result.return_value = result
        waiting = [SimpleNamespace(not_done=futures[i:]) for i in range(3)]
        with (TemporaryDirectory() as tmp, redirect_stdout(output),
              patch('subprocess.check_output', return_value='b,0,0\na,0,0'),
              patch('subprocess.run', side_effect=AssertionError('unexpected GPU use')),
              patch('shutil.disk_usage', return_value=SimpleNamespace(free=10**10)),
              patch('concurrent.futures.ThreadPoolExecutor') as executor,
              patch('concurrent.futures.wait', side_effect=waiting) as wait,
              patch.object(sys, 'stdin', SimpleNamespace(buffer=io.BytesIO(raw)))):
            pool = executor.return_value.__enter__.return_value
            pool.submit.side_effect = futures
            path = Path(tmp).resolve()/'archive'
            path.write_bytes(raw)
            with patch.object(sys, 'argv', ['-', trial.sha256(raw).hexdigest(), str(path), cmd[-1]]):
                exec(cmd[cmd.index('-c')+1], {})
        self.assertEqual(pool.submit.call_count, 2)
        self.assertEqual(wait.call_count, 3)
        self.assertTrue(all(c.args == (futures,) and c.kwargs == {'timeout': 15}
                            for c in wait.call_args_list))
        self.assertEqual(output.getvalue(), 'E1158 running 1\nE1158 running 2\n'+json.dumps(results)+'\n')
        self.assertEqual(trial.response(output.getvalue().encode()), results)

    def test_reject_noise_reordered_heartbeats_and_malformed_json(self):
        failed = {name: dict(failed=1, reason='timeout') for name in trial.SCHEDULE}
        good = json.dumps(failed).encode()+b'\n'
        pulse = b'E1158 running 1\n'
        skip = b'{"skipped": "low space"}\n'
        self.assertEqual(trial.response(good), failed)
        self.assertEqual(trial.response(skip), {'skipped': 'low space'})
        excess = b''.join(f'E1158 running {i}\n'.encode() for i in range(1, 15))
        for raw in (b'', pulse, b'warning\n'+good, good+b'warning\n', good[:-1], b'\n'+good,
                    b'E1158 running 2\n'+good, pulse+pulse+good, excess+good,
                    pulse+skip, pulse+b'junk\n'+good, b' '+good, good+good, b'[]\n',
                    good.replace(b'"failed": 1', b'"failed": 1, "failed": 2'),
                    good.replace(b'"failed": 1', b'"failed": NaN'),
                    good.replace(b'"failed": 1', b'"failed": true'),
                    good.replace(b'"failed": 1', b'"failed": 1, "job": "mixed"'),
                    good.replace(b'"failed": 1', b'"error": 1'),
                    b'{"skipped": "other"}\n', b'{"sustain-a": {}}\n'):
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                trial.response(raw)

    def test_no_publication_for_noisy_channel(self):
        with (TemporaryDirectory() as tmp, patch.object(trial, 'DIR', Path(tmp)/'trial'),
              patch.object(trial, 'bundle', return_value=b'trial'),
              patch.object(trial, 'measure', return_value=b'warning\n{"skipped": "low space"}\n')):
            with self.assertRaises(ValueError):
                trial.once(None, ['a', 'b'], Mock(), Mock())
            self.assertEqual([p.name for p in trial.DIR.iterdir()], ['started.json'])

    def test_no_repeat_after_interrupted_transfer(self):
        guard, budget = Mock(), Mock()
        with (TemporaryDirectory() as tmp, patch.object(trial, 'DIR', Path(tmp)/'trial'),
              patch.object(trial, 'bundle', return_value=b'trial'),
              patch.object(trial, 'measure', side_effect=ConnectionError('lost')) as send):
            with self.assertRaises(ConnectionError):
                trial.once(None, ['a', 'b'], budget, guard)
            trial.once(None, ['a', 'b'], budget, guard)
            budget.reserve.assert_called_once()
            send.assert_called_once()
            self.assertTrue((trial.DIR/'started.json').is_file())
            self.assertFalse((trial.DIR/'summary.json').exists())

    def test_no_timing_claim_on_incomplete_work(self):
        failed = {k: dict(failed=1) for k in trial.SCHEDULE}
        self.assertTrue(all(v == dict(qualified=False) for v in trial.summary(failed).values()))
        failed.pop('sustain-b')
        with self.assertRaisesRegex(ValueError, 'Missing'):
            trial.summary(failed)


if __name__ == '__main__':
    unittest.main()
