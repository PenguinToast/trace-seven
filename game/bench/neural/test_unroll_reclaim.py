"""Local receipt and authorization tests for reclaiming private input copies."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call

sys.path.insert(0, str(Path(__file__).resolve().parent))
import unroll_reclaim as reclaim


class ReclaimInputs(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.plan = SimpleNamespace(TARGET=self.root/'cloud-example', LAUNCH='a'*64)
        self.slot = dict(files=650, bytes=200000000, missing=0)
        self.preview = dict(launch=self.plan.LAUNCH, token='b'*64, committed=False, seed=False,
                            slots={'0': self.slot, '1': self.slot}, total_bytes=2*self.slot['bytes'])
        self.result = dict(self.preview, committed=True)
        self.pending = self.root/'cloud-example.preview.json'
        self.done = self.root/'cloud-example.done.json'
        self.guard = Mock()
        self.retire = Mock(return_value=self.preview)

    def apply(self, run=True):
        reclaim.retire_one(self.root, self.plan, self.slot, self.retire, self.guard, run)

    def test_only_complete_private_copies_from_the_original_launch(self):
        self.apply(run=False)
        self.retire.assert_called_once_with()
        self.assertEqual(list(self.root.iterdir()), [])
        slots = self.preview['slots']
        seed = dict(files=1, bytes=1234, missing=0)
        for change in (dict(launch='f'*64), dict(committed=True), dict(seed=True),
                       dict(seed=True, slots={'inputs': seed}), dict(slots=dict(slots, inputs=seed)),
                       dict(slots={'0': self.slot}), dict(slots={**slots, '1': dict(self.slot, missing=1)}),
                       dict(slots={**slots, '0': dict(self.slot, files=649)}),
                       dict(total_bytes=self.preview['total_bytes']-1)):
            with self.subTest(change=change), self.assertRaisesRegex(RuntimeError, 'private inputs'):
                reclaim.check_inventory(dict(self.preview, **change), self.plan.LAUNCH, self.slot)

    def test_lost_guard_after_preview_cannot_authorize_commit(self):
        self.guard.side_effect = [None, RuntimeError('lost claim')]
        with self.assertRaisesRegex(RuntimeError, 'lost claim'):
            self.apply()
        self.retire.assert_called_once_with()
        self.assertFalse(self.pending.exists())
        self.assertFalse(self.done.exists())

    def test_resume_requires_original_inventory_and_token(self):
        self.pending.write_text(json.dumps(self.preview))
        self.retire.return_value = dict(self.preview, token='c'*64)
        with self.assertRaisesRegex(RuntimeError, 'pending input inventory'):
            self.apply()
        self.retire.assert_called_once_with()
        self.assertEqual(json.loads(self.pending.read_bytes()), self.preview)
        self.assertFalse(self.done.exists())

    def test_interrupted_commit_rechecks_inventory_and_never_repeats_completed_work(self):
        def dispatch(*, preview=None):
            if preview is None:
                return self.preview
            self.assertEqual(json.loads(self.pending.read_bytes()), self.preview)
            self.assertEqual(preview, self.preview)
            raise ConnectionError('interrupted')

        self.retire.side_effect = dispatch
        with self.assertRaises(ConnectionError):
            self.apply()
        self.assertFalse(self.done.exists())
        self.retire.reset_mock()
        self.retire.side_effect = [self.preview, self.result]
        self.apply()
        self.assertEqual(self.retire.call_args_list, [call(), call(preview=self.preview)])
        self.assertEqual(json.loads(self.done.read_bytes()), self.result)
        self.retire.reset_mock()
        self.retire.side_effect = [dict(self.preview, total_bytes=0)]
        self.apply()
        self.retire.assert_called_once_with()

    def test_wrong_commit_or_lost_guard_cannot_publish_done(self):
        self.retire.side_effect = [self.preview, dict(self.result, token='d'*64)]
        with self.assertRaisesRegex(RuntimeError, 'Different cleanup'):
            self.apply()
        self.assertFalse(self.done.exists())
        self.retire.side_effect = [self.preview, self.result]
        self.guard.side_effect = [None, None, RuntimeError('lost after commit')]
        with self.assertRaisesRegex(RuntimeError, 'lost after commit'):
            self.apply()
        self.assertFalse(self.done.exists())

    def test_done_requires_matching_preview_and_absent_copies(self):
        self.done.write_text(json.dumps(self.result))
        with self.assertRaisesRegex(RuntimeError, 'Unsafe local evidence'):
            self.apply()
        self.pending.write_text(json.dumps(dict(self.preview, token='c'*64)))
        with self.assertRaisesRegex(RuntimeError, 'Changed prior cleanup'):
            self.apply()
        self.retire.assert_not_called()
        self.pending.write_text(json.dumps(self.preview))
        with self.assertRaisesRegex(RuntimeError, 'Copies present'):
            self.apply()
        self.retire.assert_called_once_with()


if __name__ == '__main__':
    unittest.main()
