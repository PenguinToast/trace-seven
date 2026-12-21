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
            self.assertEqual(trial.summary(json.loads(buf.getvalue())), {'skipped': cause})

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
