"""Exercise the actual child pipes and the admission rules for the paired panels."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import queue_lagged as runner


CHILD = """
import json, sys, time
from pathlib import Path
kind, name, path, mode = sys.argv[1:]
root = Path(path)
if kind == '--train':
    print('shadow replay deal 419 step 1026: Unsupported Nanisivik Grid subroutine', file=sys.stderr)
    if mode == 'fail':
        sys.exit(9)
    if mode == 'empty':
        sys.exit(0)
    directory = root / name
    directory.mkdir(exist_ok=True)
    marker = directory / '0000.ready.json'
    if not marker.exists():
        tmp = marker.with_suffix('.tmp')
        tmp.write_text(json.dumps(dict(log=[dict(peak_MiB=int(mode))])))
        tmp.replace(marker)
    if mode == '16384':
        until = time.monotonic() + 5
        while not (root / 'panel').exists() and time.monotonic() < until:
            time.sleep(.02)
        assert (root / 'panel').exists()
    print(json.dumps(dict(verified=432)))
else:
    assert (root / 'control' / '0000.ready.json').exists()
    (root / 'panel').touch()
    print(json.dumps(dict(panel=name)))
"""


class PairedChildren(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.program = self.root/'tiny.py'
        self.program.write_text(CHILD)
        self.err = StringIO()

    def run_children(self, mode, resumed=False):
        with patch.object(runner, '__file__', str(self.program)), redirect_stdout(StringIO()), redirect_stderr(self.err):
            return runner.run_pair(SimpleNamespace(directory=self.root), [str(self.root), mode],
                                   'control', 'direct', resumed=resumed)

    def test_recovery_keeps_json_metrics_clean_on_both_launches(self):
        pair = self.run_children('16384')
        self.assertLess(pair['panel'][0], pair['train'][1])
        self.assertEqual(json.loads((self.root/'control.log').read_bytes()), dict(verified=432))
        resumed = self.run_children('14000', True)
        self.assertLessEqual(resumed['train'][1], resumed['panel'][0])
        self.assertEqual((self.root/'logs/control.stderr.log').read_text().count('shadow replay'), 2)
        self.assertEqual(json.loads((self.root/'logs/direct.log').read_bytes()), dict(panel='direct'))

    def test_defer_for_headroom(self):
        pair = self.run_children('16385')
        self.assertLessEqual(pair['train'][1], pair['panel'][0])

    def test_failed_training_preserves_diagnostic_and_skips_panel(self):
        with self.assertRaisesRegex(RuntimeError, 'train child, exit 9'):
            self.run_children('fail')
        self.assertIn('shadow replay', self.err.getvalue())
        self.assertFalse((self.root/'panel').exists())

    def test_no_panel_after_empty_success(self):
        with self.assertRaisesRegex(ValueError, 'committed update'):
            self.run_children('empty')
        self.assertFalse((self.root/'panel').exists())
