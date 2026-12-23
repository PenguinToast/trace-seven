"""Exercise E1522 guards on private fixtures without a worker or cloud API."""
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_expired as cleanup


class ExpiredAdvance(unittest.TestCase):
    def setUp(self):
        self.enterContext(redirect_stdout(StringIO()))
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.evidence = self.root/'receipts'
        self.sources = [(name, self.root/name/'attempt', str(i)*64)
                        for i, name in enumerate(cleanup.PACKAGES, 1)]
        self.calls = []
        self.guard = lambda: None

    def test_four_immediate_predecessors_are_ineligible(self):
        plans = cleanup.reserve.space_check.BASES
        forks = cleanup.fork_plan
        current = [(forks.TARGETS[i].absolute(), forks.PINS[i][1]) for i in (1, 0)]
        current += [(p.TARGET.absolute(), p.LAUNCH) for p in plans[:2]]
        cleanup.check_bases(current)
        for wrong in (current[:-1], current[::-1], current[:-1]+[(plans[2].TARGET.absolute(), plans[2].LAUNCH)]):
            with self.assertRaisesRegex(RuntimeError, 'staging bases'):
                cleanup.check_bases(wrong)
        with self.assertRaisesRegex(RuntimeError, 'expired studies'):
            self.release(True, self.sources[:1])
        with self.assertRaisesRegex(RuntimeError, 'expired studies'):
            self.release(True, [*self.sources, (cleanup.space.OUTLOOK, self.root, '3'*64)])
        self.assertEqual(self.calls, [])

    def release(self, commit, sources=None, *, fail_second=False, stale=False, private=False):
        def store(name, secret):
            return {'scratch': SimpleNamespace(run=name, lane='scratch', bucket=cleanup.reserve.summit_reclaim.BUCKET)}

        def closed(ssh, path, key, archive, *, seed, guard, preview=None):
            self.assertTrue(seed)
            self.assertIs(guard, self.guard)
            self.assertEqual(path.parent.name, archive.run)
            self.calls.append((archive.run, preview is not None))
            if fail_second and archive.run == cleanup.space.UNROLL:
                raise ValueError('Changed R2 payload')
            _, size, n = cleanup.PACKAGES[archive.run]
            slots = {s: dict(files=0, bytes=0, missing=n+1) for s in ('0', '1')}
            slots['inputs'] = dict(files=1, bytes=size, missing=0)
            if private:
                slots['1'] = dict(files=1, bytes=1, missing=n)
                slots['inputs']['bytes'] -= 1
            row = dict(launch=key, seed=True, committed=False, slots=slots, total_bytes=size,
                       token='c'*64 if stale and len(self.calls) > 2 else 'a'*64)
            if preview is not None:
                self.assertEqual(row, preview)
                return dict(row, committed=True)
            return row

        with patch.object(cleanup.d, 'archives', store), patch.object(cleanup.retire_sequence, 'closed_inputs', closed):
            cleanup.release(None, self.sources if sources is None else sources, None, self.guard, self.evidence, commit)

    def test_preview_is_read_only_and_apply_checks_both_first(self):
        self.release(False)
        pair = [(p, False) for p in cleanup.PACKAGES]
        self.assertEqual(self.calls, pair)
        self.assertFalse(self.evidence.exists())
        self.calls.clear()
        self.release(True)
        self.assertEqual(self.calls, pair+[(p, c) for p in cleanup.PACKAGES for c in (False, True)])
        self.assertEqual(len(list(self.evidence.iterdir())), 4)
        for p in cleanup.PACKAGES:
            preview = cleanup._read(self.evidence/(p+'.preview.json'))
            self.assertEqual(cleanup._read(self.evidence/(p+'.done.json')), dict(preview, committed=True))
        self.calls.clear()
        with self.assertRaisesRegex(RuntimeError, 'existing Advance retirement'):
            self.release(True)
        self.assertEqual(self.calls, pair)

    def test_no_first_removal_if_either_pair_is_unverified(self):
        with self.assertRaisesRegex(ValueError, 'R2 payload'):
            self.release(True, fail_second=True)
        with self.assertRaisesRegex(RuntimeError, 'only one shared'):
            self.release(True, private=True)
        self.assertFalse(any(commit for _, commit in self.calls))
        self.calls.clear()
        with self.assertRaisesRegex(RuntimeError, 'Changed staging preview'):
            self.release(True, stale=True)
        self.assertFalse(any(commit for _, commit in self.calls))
        self.assertFalse(any(self.evidence.iterdir()))


if __name__ == '__main__':
    unittest.main()
