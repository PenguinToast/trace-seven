"""Verify the single-round TS recovery and its offline evidence."""
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import bounded_replicates as report
import queue_focus_recovery as recovery


class Manual:
    def __init__(self, path, exe, reference=False, *, retry=None, audit=None, defer_hashes=True):
        self.workload = path
        self.exe = exe
        self.spec = json.loads(path.read_bytes())
        self.reference = reference
        self.shadow = not reference
        self.retry = retry
        self.audit = audit
        self.defer_hashes = defer_hashes


class FocusRecovery(unittest.TestCase):
    def setUp(self):
        self.dir = Path(self.enterContext(TemporaryDirectory()))
        self.file = self.dir/'0011.json'
        self.file.write_text(json.dumps(dict(games=2, seed='example', pairs=['a', 'b'])))
        self.sim = Manual(self.file, 'sim', audit=object())
        self.jobs = [dict(index=i) for i in range(2)]
        self.kwargs = dict(simulator=self.sim, sample=True, record=True)
        self.path = self.dir/'recovery-order.json'

    def run_retry(self, play):
        return recovery.retry_all(play, ({}, self.jobs), self.kwargs, self.sim, self.path)

    def test_audits_original_jobs_with_unchanged_inputs(self):
        def play(config, jobs, *, simulator, sample, record):
            self.assertIs(simulator.audit, self.sim.audit)
            self.assertIs(jobs, self.jobs)
            self.assertTrue(simulator.reference and sample and record and simulator.defer_hashes)
            self.assertEqual(simulator.spec, dict(self.sim.spec, ordinals=[0, 1]))
            simulator.trace = [[2], [1]]
            simulator.digests = ['a', 'b']
            return [{'winner': 'corp'}, {'winner': 'runner'}], [1, 2, 3, 4]
        self.run_retry(play)
        self.assertEqual(self.sim.trace, [[2], [1]])
        self.assertEqual(self.sim.digests, ['a', 'b'])
        self.assertNotIn('ordinals', self.sim.spec)
        with self.assertRaises(FileExistsError):
            self.run_retry(play)

    def test_rejects_missing_audit_reordered_or_incomplete_games(self):
        self.jobs.reverse()
        with self.assertRaises(ValueError):
            self.run_retry(None)
        self.jobs.reverse()
        self.sim.audit = None
        with self.assertRaises(ValueError):
            self.run_retry(None)
        self.sim.audit = object()
        with self.assertRaises(ValueError):
            self.run_retry(lambda *a, **kw: ([{'winner': None}], []))
        self.assertFalse(hasattr(self.sim, 'trace'))

    def test_other_rollouts_do_not_change(self):
        def ordinary(**kwargs):
            return kwargs
        self.assertEqual(recovery.reroute(ordinary)(**self.kwargs), self.kwargs)

    def test_reader_binds_recovery_script_and_all_ordinals(self):
        raw = json.dumps(dict(games=432, seed='focus-a/11/0')).encode()
        sha = hashlib.sha256(raw).hexdigest()
        info = dict(arm='focused', iteration=11, games=432, simulator='policy.ts', audit='audit.ts',
                    schedule=sha, failed=recovery.FAILED,
                    recovery=hashlib.sha256(Path(recovery.__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest())
        files = {'key.json': raw, 'recovery.json': json.dumps(info).encode()}
        with patch.object(recovery, 'SCHEDULE', sha):
            for n in [432, 431]:
                files['recovery-order.json'] = json.dumps(dict(json.loads(raw), ordinals=list(range(n)))).encode()
                if n == 432:
                    self.assertEqual(report.focus_recovery(files, 'key'), info)
                else:
                    with self.assertRaises(ValueError):
                        report.focus_recovery(files, 'key')
            info['recovery'] = '0'*64
            files['recovery.json'] = json.dumps(info).encode()
            with self.assertRaisesRegex(ValueError, 'changed Focus'):
                report.focus_recovery(files, 'key')
