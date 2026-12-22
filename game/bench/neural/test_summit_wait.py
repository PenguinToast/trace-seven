"""Keep both pending comparisons ahead of the unchanged scaling run."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_wait as waiter


class PlanningQueue(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.after = root/'unroll'/'attempt-prior'
        receipt = root/'lease.json'
        receipt.write_text('{}')
        self.proof = root/'sequence.json', self.after/'unroll.json'
        self.flags = [False, False]
        mod = waiter.summit
        self.args = root/'summit'/'attempt-next', receipt, mod.space.shared_failed.INSTANCE, root, self.after
        self.enterContext(patch.object(mod.plan, 'TARGET', root/'summit'))
        self.enterContext(patch.object(mod, 'inputs'))
        self.enterContext(patch.object(mod.follow, 'selection'))
        self.safe = self.enterContext(patch.object(mod.prior, 'safe'))
        self.claim = self.enterContext(patch.object(mod, 'launch'))
        self.sleep = self.enterContext(patch.object(waiter.time, 'sleep', side_effect=AssertionError))
        self.enterContext(patch.object(waiter, 'pending', return_value=(self.proof[0], lambda _: self.value(0))))
        self.enterContext(patch.object(mod, 'contract', return_value=(self.proof[1], lambda _: self.value(1))))

    def value(self, i):
        return dict(replication=dict(passes=self.flags[i]))

    def publish(self, i):
        if i == 1:
            self.after.mkdir(parents=True)
            (self.after/'selection.json').write_text('{}')
        self.proof[i].write_text(json.dumps(self.value(i)))

    def test_no_entry_before_both_reports(self):
        waiter.watch(*self.args)
        self.claim.assert_not_called()
        def advance(_):
            self.claim.assert_not_called()
            self.publish(int(self.proof[0].exists()))
        self.sleep.side_effect = advance
        waiter.watch(*self.args, run=True)
        self.assertEqual(self.sleep.call_count, 2)
        self.claim.assert_called_once_with(*self.args, run=True)

    def test_each_positive_reserves_replication(self):
        for i in (0, 1):
            self.flags[i] = True
            self.publish(i)
            waiter.watch(*self.args, run=True)
            self.claim.assert_not_called()
            self.flags[i] = False
            if i == 0:
                self.publish(i)
                self.assertFalse(self.after.exists())

    def test_changed_or_non_boolean_decision_stops_before_launch(self):
        self.publish(0)
        self.publish(1)
        for value in (True, 0):
            self.flags[1] = value
            with self.assertRaisesRegex(ValueError, 'Changed planning'):
                waiter.watch(*self.args, run=True)
        self.proof[0].write_text('{"replication":{"passes":0}}')
        with self.assertRaisesRegex(ValueError, 'Non-boolean'):
            waiter.watch(*self.args, run=True)
        self.claim.assert_not_called()

    def test_competing_attempt_or_lost_watchdog_blocks_handoff(self):
        self.publish(0)
        self.publish(1)
        self.safe.side_effect = [None, None, ValueError('expired')]
        with self.assertRaisesRegex(ValueError, 'expired'):
            waiter.watch(*self.args, run=True)
        self.safe.side_effect = None
        (self.after.parent/'attempt-other').mkdir()
        with self.assertRaisesRegex(ValueError, 'Another Unroll'):
            waiter.watch(*self.args, run=True)
        self.claim.assert_not_called()


if __name__ == '__main__':
    unittest.main()
