"""E770 handoff with a synthetic thirteen-study chain and no external services."""
from contextlib import chdir, redirect_stdout
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mechanics_space as space


class MechanicsSpace(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(io.StringIO()))
        root = Path('.neural').absolute()
        root.mkdir()
        self.receipt = root/'lease.json'
        self.lease = dict(id=3, gpu='test')
        self.receipt.write_text(json.dumps(self.lease))
        self.devices = ['a', 'b']
        self.ssh = MagicMock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'original'
        self.budget = MagicMock()
        self.plan = SimpleNamespace(TARGET=root/'cloud-mechanics-e770', LAUNCH='d'*64)
        self.enterContext(patch.dict(sys.modules, mechanics_plan=self.plan))
        self.history = {}
        claim = b'clean ticket'
        claim_pin = sha256(claim).hexdigest()
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': claim_pin}))

        def selection(folder, receipt, key, instance):
            return dict(plan=key, project=folder.parent.name, attempt=folder.name, lease=space.d.digest(receipt))

        self.enterContext(patch.object(space.follow, 'selection', selection))
        prior = None
        studies = space.retire_workloads.STUDIES
        for n, name in enumerate([*reversed(space.HISTORY), self.plan.TARGET.name]):
            past = self.history[name] = root/name/f'attempt-{n:032x}'
            (past/'outbox').mkdir(parents=True)
            module = {space.shared.TARGET.name: space.shared, self.plan.TARGET.name: self.plan,
                      **{key: study[0] for key, study in studies.items()}}.get(name)
            key = module.LAUNCH if module else f'{n:064x}'
            row = selection(past, self.receipt, key, 3)
            raw = json.dumps(dict(row, after=prior)).encode()
            (past/'selection.json').write_bytes(raw)
            (past/'claimed.json').write_bytes(claim)
            (past/'campaign.log').write_text(f'dual plan {name} {key}\nattempt {past}\n')
            prior = dict(row, sha256=sha256(raw).hexdigest())
            if module is self.plan:
                self.folder = past
                for p in ('uploads.lock', 'outbox/uploads.lock'):
                    (past/p).touch()
                self.receipt.with_suffix('.stream').write_text(json.dumps(dict(
                    lease=self.lease, host='original', campaign=prior['sha256'],
                    sha256=claim_pin, claimed=str(past/'claimed.json'))))
                continue
            (past/'deployed.json').write_text(json.dumps(dict(key=key, attempt=past.name, devices=self.devices)))
            if module:
                if module is space.shared:
                    self.after = past
                    self.enterContext(patch.object(space, 'SELECTION', prior['sha256']))
                    report = 'shared.verified.json'
                else:
                    report = studies[name][1]
                for path in (report, 'outbox/uploads.json', 'load.jsonl', *(j+'.tar.gz' for j in module.SEEDS)):
                    (past/path).touch()

        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['unused'],
                          archives=lambda name, _: dict(scratch=name),
                          devices=lambda *_: self.devices, execute=lambda *_: '12000000000'))
        self.enterContext(patch.multiple(space.d.v, watching=lambda *_: True, project_deadline=lambda *_: 10**12))
        self.captured = self.enterContext(patch.object(space.shared_failed, 'captured', return_value=True))
        self.approved = self.enterContext(patch.object(space.peer_follow, 'signed_off', return_value=True))
        self.calls = []
        self.inputs = dict(slots={'0': {}, '1': {}}, seed=False, total_bytes=695000000)
        self.workloads = dict(files=4, batches=[{}])

        def process(label):
            def call(ssh, folder, launch, store, *, guard, preview=None, **kwargs):
                guard()
                self.assertEqual((folder.parent.name, self.history[store]), (store, folder))
                self.calls.append((store, label, preview is not None))
                if label == 'workloads':
                    plan, filename, size, *_ = studies[store]
                    self.assertEqual(launch, plan.LAUNCH)
                    data = dict(self.workloads, total_bytes=4*size)
                else:
                    self.assertEqual((folder, launch), (self.after, space.shared.LAUNCH))
                    filename = 'shared.verified.json'
                    data = self.inputs if label == 'inputs' else dict(files=480, batches=[{}, {}], total_bytes=600)
                self.assertEqual(kwargs, dict(seed=False) if label == 'inputs' else
                                 dict(devices=self.devices, report=folder/filename))
                row = dict(data, launch=launch, committed=False)
                if preview is not None:
                    self.assertEqual(preview, row)
                    self.assertEqual(json.loads((self.folder/f'{store}.{label}.preview.json').read_bytes()), row)
                return dict(row, committed=preview is not None)
            return call

        def handoff(ssh, after, spec, store, devices, guard):
            guard()
            self.assertEqual((after, spec.launch, store, devices),
                             (self.after, space.shared.LAUNCH, self.after.parent.name, self.devices))
            self.assertEqual(len(list(self.folder.glob('*.preview.json'))), 4)
            self.calls.append((store, 'weights', True))
            return 4_630_000_000

        self.enterContext(patch.object(space.retire_tapes, 'retire', process('tapes')))
        self.enterContext(patch.object(space.retire_sequence, 'closed_inputs', process('inputs')))
        self.enterContext(patch.object(space.retire_workloads, 'retire', process('workloads')))
        self.enterContext(patch.object(space.retire_rounds, 'handoff', handoff))

    def release(self, guard=lambda: None):
        space.release(self.ssh, self.folder, self.plan.LAUNCH, self.after, self.receipt, self.lease,
                      self.devices, None, guard, self.budget)

    def test_verified_copies_only_and_no_reentry(self):
        self.release()
        self.approved.assert_called_once_with('mechanics', self.after, 'shared.verified.json')
        self.captured.assert_called_with(self.history['cloud-shared-e721'])
        expected = [(self.after.parent.name, 'tapes'), (self.after.parent.name, 'inputs'),
                    ('cloud-range-e712', 'workloads'), ('cloud-span-e542', 'workloads')]
        self.assertEqual(self.calls, [(s, k, False) for s, k in expected]
                         + [(self.after.parent.name, 'weights', True)] + [(s, k, True) for s, k in expected])
        self.assertEqual(len(list(self.folder.glob('*.done.json'))), 4)
        with self.assertRaisesRegex(RuntimeError, 'deployment'):
            self.release()
        self.assertEqual(len(self.calls), 9)

    def test_changed_old_selection_or_lost_failure_capture(self):
        self.captured.return_value = False
        with self.assertRaisesRegex(RuntimeError, 'E721'):
            self.release()
        self.captured.return_value = True
        path = self.history['cloud-readout-e593']/'selection.json'
        path.write_bytes(path.read_bytes()+b' ')
        with self.assertRaisesRegex(RuntimeError, 'predecessor'):
            self.release()
        self.assertFalse(self.calls)

    def test_deny_missing_signoff_wrong_host_or_expiring_supervision(self):
        self.approved.return_value = False
        with self.assertRaisesRegex(RuntimeError, 'sign-off'):
            self.release()
        self.approved.return_value = True
        with patch.object(space.d.v, 'project_deadline', return_value=space.time.time()+400):
            with self.assertRaisesRegex(RuntimeError, 'supervised'):
                self.release()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'wrong'
        with self.assertRaisesRegex(RuntimeError, 'host'):
            self.release()
        self.assertFalse(self.calls)

    def test_delta_base_or_missing_workload_blocks_all_commits(self):
        self.inputs['seed'] = True
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.release()
        self.inputs['seed'] = False
        self.workloads['files'] -= 1
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.release()
        self.assertFalse(any(committed for _, _, committed in self.calls))

    def test_interruption_during_handoff_stops_next_request(self):
        def guard():
            if any(committed for _, _, committed in self.calls):
                (self.after/'shared.verified.json').write_text('changed')
        with self.assertRaisesRegex(RuntimeError, 'evidence'):
            self.release(guard)
        self.assertEqual(self.calls[-1], (self.after.parent.name, 'weights', True))
        self.assertFalse(list(self.folder.glob('*.done.json')))

    def test_preserved_failure_is_still_required_after_the_previews(self):
        self.captured.side_effect = [True, False]
        with self.assertRaisesRegex(RuntimeError, 'E721'):
            self.release()
        self.assertEqual(len(self.calls), 4)
        self.assertFalse(any(committed for _, _, committed in self.calls))


if __name__ == '__main__':
    unittest.main()
