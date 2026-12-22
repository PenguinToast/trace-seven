"""Keep the replication and long-run queues separate on the two Unroll paths."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_unroll as operator
import summit_follow as summit


class FreshComparison(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.after = root/'unroll'/operator.ATTEMPT
        self.after.mkdir(parents=True)
        self.folder = root/'summit'/'attempt-new'
        self.folder.parent.mkdir()
        self.receipt = root/'lease.json'
        self.receipt.write_text('{}')
        self.args = (self.folder, self.receipt, 1, root/'tools', self.after)
        self.cadence = root/'cadence.verified.json'
        self.result = self.after/'unroll.verified.json'
        self.handoff = self.enterContext(patch.object(summit, 'handoff',
            return_value=(self.result, lambda _: self.second)))
        self.enterContext(patch.object(operator.unroll, 'contract',
            return_value=(self.cadence, lambda _: self.first)))
        self.enterContext(patch.object(operator.prior, 'safe'))
        self.enterContext(patch.object(operator.follow, 'selection'))
        self.enterContext(patch.object(operator, 'inputs'))
        self.start = self.enterContext(patch.object(summit, 'start'))
        self.publish(False, False)

    def publish(self, first, second):
        self.first = dict(games=69120, replication=dict(passes=first))
        self.second = dict(games=69120, replication=dict(passes=second))
        self.cadence.write_text(json.dumps(self.first))
        self.result.write_text(json.dumps(self.second))

    def test_replicated_cadence_or_positive_unroll_never_claims(self):
        self.publish(True, False)
        with self.assertRaisesRegex(ValueError, 'Cadence takes priority'):
            operator.watch(*self.args, run=True)
        self.publish(False, True)
        operator.watch(*self.args, run=True)
        self.start.assert_not_called()
        self.assertFalse(self.folder.exists())

    def test_recheck_both_reports_and_absence_of_competitor(self):
        self.first['games'] -= 1
        with self.assertRaisesRegex(ValueError, 'Cadence result'):
            operator.watch(*self.args, run=True)
        self.publish(False, False)
        self.second['replication']['passes'] = True
        with self.assertRaisesRegex(ValueError, 'Changed planning evidence'):
            operator.watch(*self.args, run=True)
        self.publish(False, False)
        operator.watch(*self.args)
        (self.after.parent/'attempt-other').mkdir()
        with self.assertRaisesRegex(ValueError, 'Another Summit'):
            operator.watch(*self.args, run=True)
        self.start.assert_not_called()

    def test_only_after_both_negative(self):
        operator.watch(*self.args, run=True)
        self.handoff.assert_called_once_with(self.folder, self.receipt, 1, self.after,
                                             operator.ATTEMPT, operator.SELECTION, operator.storage)
        self.start.assert_called_once_with(*self.args, operator.contract, run=True, resume_wait=False)

    def test_select_route_by_attempt_even_though_the_parent_is_shared(self):
        class Reached(Exception):
            pass
        folder = operator.plan.TARGET.absolute()/'attempt-test'
        for active, other in ((operator, summit), (summit, operator)):
            after = operator.unroll.plan.TARGET.absolute()/active.ATTEMPT
            with patch.object(active, 'gate', side_effect=Reached) as used, patch.object(other, 'gate') as unused:
                with self.assertRaises(Reached):
                    operator.follow.run(folder, self.receipt, operator.plan.LAUNCH, 1, Path('tools'),
                                        after=after, quoted=True)
                used.assert_called_once_with(folder, self.receipt, operator.plan.LAUNCH, 1, after)
                unused.assert_not_called()


if __name__ == '__main__':
    unittest.main()
