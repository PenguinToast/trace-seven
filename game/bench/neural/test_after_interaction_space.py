"""Synthetic E815 to E834 admission. No worker, lease or network."""
from contextlib import chdir, redirect_stdout
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_interaction_space as space


class Handoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(io.StringIO()))
        self.after = space.expired.ACTIVE.absolute()
        self.folder = space.late_plan.TARGET.absolute()/('attempt-'+'c'*32)
        self.key = space.late_plan.LAUNCH
        for folder in (self.after, self.folder):
            (folder/'outbox').mkdir(parents=True)
            for name in ('uploads.lock', 'outbox/uploads.lock', 'claimed.json', 'selection.json'):
                (folder/name).touch()
        (self.folder/'campaign.log').write_text(f'dual plan {self.folder.parent.name} {self.key}\nattempt {self.folder}\n')
        for name in ('campaign.log', 'deployed.json', 'load.jsonl', 'outbox/uploads.json', space.previous.COMPLETE):
            (self.after/name).touch()
        for name in space.study.SEEDS:
            (self.after/(name+'.tar.gz')).touch()
        self.report = dict(devices=['interaction-a', 'interaction-b'])
        (self.after/space.REPORT).write_text(json.dumps(self.report))
        self.lease = dict(id=space.shared_failed.INSTANCE, gpu='pair')
        self.receipt = self.after.parent.parent/'lease.json'
        self.receipt.touch()
        self.receipt.with_suffix('.stream').write_text(json.dumps(dict(lease=self.lease, host='test')))
        empty = sha256(b'').hexdigest()
        self.enterContext(patch.object(space.expired, 'ANCHOR', empty))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', empty))
        self.enterContext(patch.object(space.expired_workloads, 'ADMISSION', empty))
        self.enterContext(patch.object(space.expired, '_owner'))
        self.enterContext(patch.object(space.interaction_results, 'report', return_value=self.report))
        self.enterContext(patch.object(space.follow, 'retirement_plan', return_value='verified'))
        self.ledger = space.expired.RECEIPTS.absolute()
        self.ledger.mkdir()
        labels = ['cloud-shared-e721', *(name+'.workloads' for name in space.expired_workloads.REMAINING)]
        for label in labels:
            for phase in ('preview', 'done'):
                (self.ledger/f'{label}.{phase}.json').touch()
        self.enterContext(patch.object(space, 'SIDE_SHA', empty))
        self.devices = ['left', 'right']
        self.ssh = MagicMock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'test'
        self.free = 6_600_000_000
        self.steps = []
        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['fake'],
                          archives=lambda n, _: dict(scratch=n), devices=lambda *_: self.devices,
                          execute=lambda *_: str(self.free)))
        self.enterContext(patch.object(space.d.v, 'watching', return_value=True))
        self.inputs = dict(launch=space.study.LAUNCH, seed=False, committed=False, total_bytes=2*space.LANE_BYTES,
                           slots={str(i): dict(files=645, missing=0, bytes=space.LANE_BYTES) for i in range(2)})

    def run_gate(self):
        def seed(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
            guard()
            self.assertEqual((folder, key, after), (self.folder, self.key, self.after))
            row = dict(launch=space.expired.retry.LAUNCH, seed=True, committed=False, token='e'*64,
                       slots=space.expired.RETRY_SLOTS, total_bytes=134_592_825)
            for phase in ('preview', 'done'):
                space._save(self.ledger/f'cloud-shared-e763.{phase}.json', dict(row, committed=phase == 'done'))
            self.steps.append('seed')
            return self.free

        def handoff(ssh, after, spec, archive, devices, guard):
            guard()
            self.assertEqual((after, spec, archive), (self.after, 'verified', space.study.TARGET.name))
            row = dict(launch=space.study.LAUNCH, total_bytes=4_631_660_000, committed=False)
            space._save(after/'retire-window.intent.json', row)
            space._save(after/'retire-window.done.json', dict(row, committed=True))
            self.free += row['total_bytes']
            self.steps.append('windows')
            return row['total_bytes']

        def retire(ssh, after, key, archive, *, guard, preview=None, **kw):
            guard()
            self.assertEqual((after, key, archive), (self.after, space.study.LAUNCH, space.study.TARGET.name))
            if 'seed' in kw:
                self.assertIs(kw['seed'], False)
                name, row = 'inputs', self.inputs
            else:
                self.assertEqual(kw['report'], self.after/space.REPORT)
                name = 'tapes'
                row = dict(launch=key, files=480, batches=[{}, {}], committed=False, total_bytes=180_000_000)
            if preview is None:
                return row
            self.assertEqual(preview, row)
            self.assertEqual(space.expired._read(self.folder/f'{archive}.{name}.preview.json'), row)
            self.steps.append(name)
            self.free += row['total_bytes']
            return dict(row, committed=True)

        with (patch.object(space.expired, 'release', seed), patch.object(space.tapes, 'retire', retire),
              patch.object(space.closed, 'closed_inputs', retire), patch.object(space.retire_rounds, 'handoff', handoff)):
            space.prepare(self.ssh, self.folder, self.key, self.after, self.receipt, self.lease, self.devices,
                          None, lambda: None, MagicMock())

    def test_verified_release_and_reattachment(self):
        self.run_gate()
        self.assertEqual(self.steps, ['seed', 'windows', 'tapes', 'inputs'])
        self.steps.clear()
        self.run_gate()
        for name in ('staging.json', 'deployed.json'):
            space._save(self.folder/name, dict(key=self.key, attempt=self.folder.name, devices=self.devices))
            self.run_gate()
        self.assertFalse(self.steps)
        (self.ledger/'cloud-window-e449.workloads.done.json').write_text('changed')
        with self.assertRaisesRegex(RuntimeError, 'expired receipts'):
            self.run_gate()

    def test_missing_seed_receipt_or_report_blocks_retirement(self):
        (self.after/space.REPORT).write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'terminal report'):
            self.run_gate()
        (self.ledger/'cloud-shared-e763.preview.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'Incomplete expired'):
            self.run_gate()
        self.assertFalse(self.steps)

    def test_reject_unexpected_lane_inventory(self):
        self.inputs['slots']['1']['files'] -= 1
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.run_gate()
        self.assertEqual(self.steps, ['seed'])

    def test_measured_space_required_and_no_automatic_repeat(self):
        self.free = 6_400_000_000
        with self.assertRaisesRegex(RuntimeError, 'Insufficient space'):
            self.run_gate()
        self.assertFalse((self.folder/space.COMPLETE).exists())
        with self.assertRaisesRegex(RuntimeError, 'Inspect previous'):
            self.run_gate()
        self.assertEqual(self.steps, ['seed', 'windows', 'tapes', 'inputs'])

    def test_refuse_nonexclusive_or_unquoted_chain_before_claim(self):
        for changes in [dict(quoted=False), dict(then=((self.after, 'other'),)), dict(retire_window=space.study.LAUNCH)]:
            with self.subTest(changes=changes), patch.object(space.follow, 'acquire') as claim:
                with self.assertRaisesRegex(RuntimeError, 'chain'):
                    space.follow.run(self.folder, self.receipt, self.key, self.lease['id'], None,
                                     **dict(dict(quoted=True, after=self.after), **changes))
                claim.assert_not_called()


if __name__ == '__main__':
    unittest.main()
