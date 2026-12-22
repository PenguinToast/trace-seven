"""Verify that a pending or positive screen cannot start Unroll."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import unroll_wait as waiter


class WaitTest(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.folder = root/'attempt-new'
        receipt = root/'lease.json'
        receipt.write_text('{"id": 1}')
        self.args = self.folder, receipt, 1, root, root
        self.proof = root/'sequence.verified.json'
        self.result = dict(replication=dict(passes=False), games=69120)
        u = waiter.unroll
        self.enterContext(patch.object(u, 'contract', return_value=(self.proof, lambda _: self.result)))
        self.enterContext(patch.object(u.follow, 'terminal_reporter'))
        self.safe = self.enterContext(patch.object(u.prior, 'safe'))
        self.claim = self.enterContext(patch.object(u.prior, 'standalone', return_value=False))
        self.wait = self.enterContext(patch.object(waiter.time, 'sleep'))

    def publish(self, *_):
        self.assertFalse(self.folder.exists())
        self.proof.write_text(json.dumps(self.result))

    def tearDown(self):
        self.assertFalse(self.folder.exists())

    def calls(self):
        return [call.kwargs['run'] for call in self.claim.call_args_list]

    def test_preview_never_waits_or_claims(self):
        self.publish()
        waiter.watch(*self.args)
        self.wait.assert_not_called()
        self.assertEqual(self.calls(), [False])

    def test_only_verified_negative_reaches_real_controller(self):
        self.wait.side_effect = self.publish
        waiter.watch(*self.args, run=True)
        self.wait.assert_called_once_with(20)
        self.assertEqual(self.calls(), [False, True])

    def test_positive_leaves_slot_free(self):
        self.result['replication']['passes'] = True
        self.publish()
        waiter.watch(*self.args, run=True)
        self.assertEqual(self.calls(), [False])

    def test_disagreement_and_integer_zero_cannot_claim(self):
        for flag in (True, False, 0):
            self.result['replication']['passes'] = flag
            self.publish()
            self.result['games'] -= 1
            with self.assertRaisesRegex(ValueError, 'evidence|Invalid Sequence'):
                waiter.watch(*self.args, run=True)
        self.assertEqual(self.calls(), [False]*3)

    def test_lost_lease_and_concurrent_attempt_stop_waiter(self):
        self.wait.side_effect = self.publish
        self.safe.side_effect = [None, ValueError('Lease ended')]
        with self.assertRaisesRegex(ValueError, 'Lease ended'):
            waiter.watch(*self.args, run=True)
        self.safe.side_effect = None
        (self.folder.parent/'attempt-other').mkdir()
        with self.assertRaisesRegex(ValueError, 'Another Unroll'):
            waiter.watch(*self.args, run=True)
        self.assertEqual(self.calls(), [False, False])


if __name__ == '__main__':
    unittest.main()
