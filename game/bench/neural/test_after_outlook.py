"""E1359. A replication screen controls scheduling, never the learning lineage."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_outlook as route


class OutlookHandoffTests(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.folder = root/'cloud-traverse-e1343'/('attempt-'+'1'*32)
        self.folder.parent.mkdir()
        self.after = root/'cloud-outlook-e1351'/route.ATTEMPT
        self.after.mkdir(parents=True)
        self.proof = self.after/'outlook.verified.json'
        self.receipt = root/'lease.json'
        self.receipt.write_text('{}')
        self.instance = route.space.shared_failed.INSTANCE
        self.args = self.folder, self.receipt, self.instance, root/'tools', self.after
        self.key = '2'*64
        self.gate = self.folder, self.receipt, self.key, self.instance, self.after

        def mock(obj, name, **kwargs):
            return self.enterContext(patch.object(obj, name, **kwargs))

        mock(route.plan, 'TARGET', new=self.folder.parent)
        mock(route.plan, 'LAUNCH', new=self.key)
        mock(route.traverse_results, 'protocol', return_value=SimpleNamespace(launch=self.key))
        mock(route.previous, 'protocol', return_value=route.previous.protocol())
        mock(route.previous.plan, 'TARGET', new=self.after.parent)
        self.summit = root/'summit'/'attempt-parent'
        mock(route.summit, 'origin', return_value=self.summit)
        self.summit.mkdir(parents=True)
        (self.summit/'selection.json').write_bytes(b'original')
        mock(route.summit, 'SELECTION', new=sha256(b'original').hexdigest())
        self.parent = dict(sha256=route.summit.SELECTION, plan=route.plan.parents.LAUNCH)
        selection = json.dumps(dict(after=self.parent)).encode()
        (self.after/'selection.json').write_bytes(selection)
        mock(route, 'SELECTION', new=sha256(selection).hexdigest())
        self.outlook = dict(sha256=route.SELECTION, plan=route.previous.plan.LAUNCH)
        (self.after/'claimed.json').write_bytes(b'claim')
        self.enterContext(patch.dict(route.space.shared_failed.PINS,
                                     {'claimed.json': sha256(b'claim').hexdigest()}))
        deployment = dict(key=self.outlook['plan'], attempt=self.after.name, devices=['left', 'right'])
        (self.after/'deployed.json').write_text(json.dumps(deployment))
        predecessors = {self.after: self.outlook, self.summit: self.parent}
        mock(route.follow, 'predecessor', side_effect=lambda *a: predecessors[a[-1]])
        mock(route.follow, 'selection', return_value=dict(plan=self.key))
        mock(route.follow, 'check_bases', return_value=['bases'])
        self.bases = mock(route.storage, 'check_bases')
        self.cleanup = mock(route.storage, 'previous_cleanup')
        self.safe = mock(route.prior, 'safe')
        self.admit = mock(route.peer, 'admit', return_value=True)
        self.standalone = mock(route.prior, 'standalone', return_value=False)
        self.build = mock(route.plan, 'build', return_value=dict(launch=self.key))
        mock(route.plan.parents, 'REPORT', new='a'*64)
        mock(route.plan.parents, 'PARENTS', new='b'*64)
        self.reader = mock(route.previous, 'report')

    def publish(self, passed):
        result = dict(games=69_120, replication=dict(passes=passed))
        self.reader.return_value = result
        self.proof.write_text(json.dumps(result))

    def test_dry_run_and_positive_screen_never_select_a_successor(self):
        route.watch(*self.args)
        self.reader.assert_not_called()
        with patch.object(route.time, 'sleep', side_effect=lambda _: self.publish(True)):
            route.watch(*self.args, run=True)
        self.reader.assert_called_once_with(self.after)
        with self.assertRaisesRegex(ValueError, 'Replicate Outlook'):
            route.gate(*self.gate)
        self.assertFalse(self.folder.exists())
        self.standalone.assert_not_called()
        self.admit.assert_not_called()

    def test_negative_uses_summit_optimizers_and_outlook_for_the_lease(self):
        self.publish(False)
        route.watch(*self.args, run=True)
        self.build.assert_called_once_with(self.summit, check=True)
        self.bases.assert_called_once_with(['bases'])
        self.standalone.assert_called_once()
        call = self.standalone.call_args
        self.assertEqual(call.args, self.args)
        self.assertEqual(call.kwargs['key'], self.key)
        self.assertIs(call.kwargs['predecessor'], route.contract)
        call.kwargs['validate']()
        self.proof.write_text('{}')
        with self.assertRaisesRegex(ValueError, 'publication'):
            call.kwargs['validate']()

    def test_wrong_decision_type_changed_receipts_and_replaced_proof_fail_closed(self):
        for flag in (0, None, 'false'):
            self.publish(flag)
            with self.assertRaisesRegex(ValueError, 'evidence'):
                route.watch(*self.args, run=True)
        self.publish(False)
        self.reader.return_value['games'] -= 1
        with self.assertRaisesRegex(ValueError, 'evidence'):
            route.watch(*self.args, run=True)
        self.publish(False)
        def replace(_):
            self.proof.write_text('{}')
            return self.reader.return_value

        self.reader.side_effect = replace
        with self.assertRaisesRegex(ValueError, 'evidence'):
            route.watch(*self.args, run=True)
        self.standalone.assert_not_called()

    def test_only_exact_unclaimed_waiter_can_restart(self):
        self.publish(False)
        self.folder.mkdir()
        (self.folder/'uploads.lock').touch()
        pin = self.folder/'selection.json'
        pin.write_text(json.dumps(dict(plan=self.key, after=self.outlook)))
        with self.assertRaisesRegex(ValueError, 'waiter'):
            route.watch(*self.args, run=True)
        route.watch(*self.args, run=True, resume_wait=True)
        self.assertTrue(self.standalone.call_args.kwargs['resume_wait'])
        pin.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'waiter'):
            route.watch(*self.args, run=True, resume_wait=True)
        (self.folder.parent/'attempt-other').mkdir()
        with self.assertRaisesRegex(ValueError, 'attempt'):
            route.watch(*self.args, run=True, resume_wait=True)
        self.standalone.assert_called_once()

    def test_admission_and_retained_claim_are_both_checked(self):
        self.publish(False)
        self.admit.return_value = False
        with self.assertRaisesRegex(ValueError, 'admission'):
            route.gate(*self.gate)
        self.cleanup.assert_called_once_with(self.after, ['left', 'right'])
        self.admit.assert_called_once_with('traverse', self.receipt, {})
        self.folder.mkdir()
        claim = self.folder/'claimed.json'
        claim.write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'Traverse claim'):
            route.gate(*self.gate)
        claim.write_bytes(b'claim')
        route.gate(*self.gate)
        self.admit.assert_called_once()
        self.safe.assert_called_with(self.receipt, {}, self.instance)
        (self.after/'claimed.json').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'Outlook assignment'):
            route.gate(*self.gate)

    def test_original_parent_selection_and_dispatch_cannot_be_substituted(self):
        self.publish(False)
        self.parent['sha256'] = 'e'*64
        with self.assertRaisesRegex(ValueError, 'Summit predecessor'):
            route.gate(*self.gate)
        with patch.object(route, 'gate', side_effect=ValueError('reached')) as selected, \
                patch.object(route.summit, 'gate') as old:
            with self.assertRaisesRegex(ValueError, 'reached'):
                route.follow.run(*self.gate[:-1], self.args[3], after=self.after, quoted=True)
            selected.assert_called_once_with(*self.gate)
            old.assert_not_called()


if __name__ == '__main__':
    unittest.main()
