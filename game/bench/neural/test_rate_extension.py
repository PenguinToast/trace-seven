"""Boundary between the longer queue and the frozen Rate trainer."""
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_rate_halves
import rate_extension


class ExtensionTest(unittest.TestCase):
    def test_recovery_dispatch_is_distinct_and_preserves_the_two_training_rates(self):
        job = dict(name='rate-b', outputs=['.neural/rate-b', '.neural/rate-b-controls'],
                   args=['path/native_trial.py', '.neural/rate-b', '--rate', 'scratch',
                         '--seed', 'rate-b', '--training-seed', '211', '--deals', 'rate-b-dev',
                         '--control-cache', '.neural/rate-b-controls', '--iterations', '16', '--overlap-credit'])
        extended = rate_extension.extend(job, 'rate-d', 337, 32)
        harness = rate_extension.dual_queue.queue.harness_for
        self.assertEqual(harness(job), 'queue_rate.py')
        self.assertEqual(harness(extended), 'queue_rate_halves.py')
        self.assertEqual(extended['args'][2:4], ['--rate', 'scratch'])
        self.assertEqual(extended['args'][-4:], ['--iterations', '32', '--overlap-credit', '--rate-halves'])
        self.assertEqual(extended['outputs'][1], '.neural/rate-d-controls')
        self.assertNotIn('rate-b', ' '.join(extended['args']))

    def test_midpoints_are_both_committed_policy_snapshots_with_the_same_controls(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            args = SimpleNamespace(directory=root, rate='scratch', iterations=32, run_history=True,
                                   validate=False, smoke=False, control_cache=root / 'cache')
            for arm in ('control', 'higher'):
                target = root / arm
                target.mkdir()
                data = arm.encode()
                (target / '0015.pt').write_bytes(data)
                (target / '0015.ready.json').write_text(json.dumps({'files': {'.pt': hashlib.sha256(data).hexdigest()}}))
            trial = SimpleNamespace(digest=lambda p: hashlib.sha256(p.read_bytes()).hexdigest(),
                                    evaluate_candidate=Mock())
            queue_rate_halves.midpoint_panels(trial, args)
            self.assertEqual([x.args for x in trial.evaluate_candidate.call_args_list],
                             [(args, a + '-mid', root / a / '0015.pt', 'v6-pass') for a in ('control', 'higher')])
            (root / 'control' / '0015.pt').write_bytes(b'uncommitted')
            with self.assertRaisesRegex(ValueError, 'Uncommitted'):
                queue_rate_halves.midpoint_panels(trial, args)
            self.assertEqual(trial.evaluate_candidate.call_count, 2)
