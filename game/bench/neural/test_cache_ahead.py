"""Tests for opportunistic, budgeted staging without touching job state."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_ahead as ahead


class CacheAhead(unittest.TestCase):
    def test_preflight_rejects_an_active_or_dirty_destination(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            for name in ('uploads.lock', 'selection.json'):
                (root/name).touch()
            ahead.pending(root)
            for extra in ('claimed.json', 'staging.json', 'sequence.json'):
                (root/extra).touch()
                with self.assertRaises(RuntimeError):
                    ahead.pending(root)
                (root/extra).unlink()

    def test_transfer_and_retries_share_both_limits(self):
        ledger, guard = Mock(), Mock()
        budget = ahead.Allowance(ledger, guard, 20)
        budget.reserve(12)
        with self.assertRaises(RuntimeError):
            budget.reserve(9)
        guard.side_effect = RuntimeError('lease lost')
        with self.assertRaises(RuntimeError):
            budget.reserve(8)
        ledger.reserve.assert_called_once_with(12)
        self.assertEqual(budget.remaining, 8)

    def test_no_full_upload_or_deployment_on_miss(self):
        with TemporaryDirectory() as tmp:
            target = Path(tmp)
            raw = b'new'
            sha = sha256(raw).hexdigest()
            (target/'inputs.tar.gz').write_bytes(raw)
            (target/'jobs.json').write_text(json.dumps(dict(inputs=sha)))
            with (patch.object(ahead.dual, 'execute') as cmd, patch.object(ahead.dual, 'workspace') as make,
                  patch.object(ahead.dual, 'stage_delta') as delta, patch.object(ahead.dual, 'stage') as stage):
                cmd.return_value = '1'
                with self.assertRaisesRegex(RuntimeError, 'temporary space'):
                    ahead.cache(None, ('root', 'prior'), target, 'key', Mock())
                make.assert_not_called()
                cmd.return_value = str(12 << 30)
                delta.return_value = (None, None)
                with self.assertRaisesRegex(RuntimeError, 'No verified delta'):
                    ahead.cache(None, ('root', 'prior'), target, 'key', Mock())
                stage.assert_not_called()
                make.assert_called_once_with(None, ahead.dual.directory_for('key', 'inputs'), ['reports'], [])
                delta.return_value = (None, [sha+'  inputs.tar.gz'])
                output = ahead.cache(None, ('root', 'prior'), target, 'key', Mock())
                self.assertEqual(output, sha)
                self.assertIn(sha, cmd.call_args.args[1])


if __name__ == '__main__':
    unittest.main()
