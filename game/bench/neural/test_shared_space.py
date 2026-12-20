"""Exercise the E712 handoff with synthetic receipts and no external calls."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shared_space as space


class SharedSpace(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.receipt = root/'lease.json'
        self.lease = dict(id=3, gpu='test')
        self.receipt.write_text(json.dumps(self.lease))
        self.devices = ['a', 'b']
        self.ssh = MagicMock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'original'
        self.budget = MagicMock()

        def selection(folder, receipt, key, instance):
            return dict(plan=key, project=folder.parent.name, attempt=folder.name, lease='same')

        self.enterContext(patch.object(space.follow, 'selection', selection))
        prior = None
        for module in (space.range_plan, space.shared_plan):
            target = root/module.TARGET.name
            self.enterContext(patch.object(module, 'TARGET', target))
            attempt = target/('attempt-'+str(int(prior is not None))*32)
            (attempt/'outbox').mkdir(parents=True)
            record = selection(attempt, self.receipt, module.LAUNCH, 3)
            if prior:
                record['after'] = prior
            raw = json.dumps(record).encode()
            (attempt/'selection.json').write_bytes(raw)
            prior = dict(record, sha256=sha256(raw).hexdigest())
            (attempt/'campaign.log').write_text(f'dual plan {target.name} {module.LAUNCH}\nattempt {attempt}\n')
            if module is space.range_plan:
                self.after = attempt
                (attempt/'range.verified.json').write_text('{}')
                (attempt/'outbox/uploads.json').write_text('{}')
                (attempt/'deployed.json').write_text(json.dumps(dict(
                    key=module.LAUNCH, devices=self.devices, attempt=attempt.name)))
            else:
                self.folder = attempt
                for name in ('claimed.json', 'uploads.lock', 'outbox/uploads.lock'):
                    (attempt/name).touch()
                self.receipt.with_suffix('.stream').write_text(json.dumps(dict(
                    campaign=prior['sha256'], claimed=str(attempt/'claimed.json'),
                    lease=self.lease, host='original')))

        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['unused'],
                                         archives=lambda *_: dict(scratch=object()),
                                         devices=lambda *_: self.devices, execute=lambda *_: '12000000000'))
        self.enterContext(patch.multiple(space.d.v, watching=lambda *_: True, project_deadline=lambda *_: 10**12))
        self.signoff = self.enterContext(patch.object(space.peer_follow, 'signed_off', return_value=True))
        self.steps = []
        self.tapes = dict(files=2880, batches=[{}]*10, total_bytes=1000)
        self.inputs = dict(slots={'0': {}, '1': {}}, seed=False, total_bytes=100)

        def process(label, data):
            def call(ssh, attempt, launch, store, *, guard, preview=None, **kwargs):
                guard()
                self.assertEqual((attempt, launch), (self.after, space.range_plan.LAUNCH))
                self.assertEqual(kwargs, dict(seed=False) if label == 'inputs' else
                                 dict(devices=self.devices, report=self.after/'range.verified.json'))
                row = dict(data, launch=launch, committed=False)
                self.steps.append((label, preview is not None))
                if preview is not None:
                    self.assertEqual(preview, row)
                    self.assertEqual(json.loads(self.record(label, 'preview').read_bytes()), row)
                return dict(row, committed=preview is not None)
            return call

        self.enterContext(patch.object(space.retire_tapes, 'retire', process('tapes', self.tapes)))
        self.enterContext(patch.object(space.retire_sequence, 'closed_inputs', process('inputs', self.inputs)))

    def record(self, label, stage):
        return self.folder/f'{self.after.parent.name}.{label}.{stage}.json'

    def release(self, guard=lambda: None):
        space.release(self.ssh, self.folder, space.shared_plan.LAUNCH, self.after,
                      self.receipt, self.lease, self.devices, None, guard, self.budget)

    def test_previews_both_before_committing_only_the_confirmed_copies(self):
        self.release()
        self.signoff.assert_called_once_with('shared', self.after, 'range.verified.json')
        self.budget.reserve.assert_called_once()
        self.assertEqual(self.steps, [('tapes', False), ('inputs', False), ('tapes', True), ('inputs', True)])
        for label in ('tapes', 'inputs'):
            self.assertTrue(json.loads(self.record(label, 'done').read_bytes())['committed'])
        with self.assertRaisesRegex(RuntimeError, 'deployment'):
            self.release()
        self.assertEqual(len(self.steps), 4)

    def test_stale_deployment_or_missing_signoff_cannot_preview(self):
        self.signoff.return_value = False
        with self.assertRaisesRegex(RuntimeError, 'sign-off'):
            self.release()
        self.signoff.return_value = True
        self.devices.reverse()
        with self.assertRaisesRegex(RuntimeError, 'deployment'):
            self.release()
        self.assertFalse(self.steps)

    def test_refuse_delta_base_or_incomplete_replay_before_first_commit(self):
        self.inputs['seed'] = True
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.release()
        self.inputs['seed'] = False
        self.tapes['files'] -= 1
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.release()
        self.assertFalse(any(committed for _, committed in self.steps))

    def test_lost_signoff_between_preview_and_commit(self):
        def change():
            if self.record('inputs', 'preview').exists():
                (self.after/'range.verified.json').write_text('changed')
        with self.assertRaisesRegex(RuntimeError, 'evidence'):
            self.release(change)
        self.assertEqual(self.steps, [('tapes', False), ('inputs', False)])
        self.assertFalse(self.record('tapes', 'done').exists())

    def test_close_to_lease_stop_or_wrong_ssh_host(self):
        with patch.object(space.d.v, 'project_deadline', return_value=space.time.time()+400):
            with self.assertRaisesRegex(RuntimeError, 'supervised'):
                self.release()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'changed'
        with self.assertRaisesRegex(RuntimeError, 'host'):
            self.release()
        self.assertFalse(self.steps)
