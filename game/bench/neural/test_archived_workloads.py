"""Temporary terminal archives and in-memory R2. Never contact a worker."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import archived_workloads as schedules
from dual_report import digest
import test_retire_rounds
import window_results


class ArchivedWorkloads(unittest.TestCase):
    def setUp(self):
        f = self.fixture = test_retire_rounds.WindowRetirement()
        self.addCleanup(f.doCleanups)
        f.prepare()
        self.devices = ['a', 'b']
        self.guard = Mock()
        self.report = f.attempt.parent/'window.verified.json'
        self.report.write_text(json.dumps(window_results.report(f.attempt)))
        self.receipt = f.attempt.parent.parent/'lease.json'
        self.receipt.write_bytes(b'test lease')
        lease = digest(self.receipt.read_bytes())
        self.after = f.attempt.parent.parent/'cloud-cost-e803'/('attempt-'+'b'*32)
        self.after.mkdir(parents=True)
        prior = {}
        for folder, key in ((f.attempt, f.spec.launch), (self.after, '9'*64)):
            (folder/'claimed.json').write_bytes(b'claim')
            (folder/'deployed.json').write_text(json.dumps(dict(attempt=folder.name, key=key, devices=self.devices)))
            identity = dict(project=folder.parent.name, attempt=folder.name, plan=key, lease=lease)
            selection = json.dumps(dict(identity, after=prior)).encode()
            (folder/'selection.json').write_bytes(selection)
            prior = dict(identity, sha256=digest(selection))
        self.enterContext(patch.object(schedules, 'ANCHOR', prior['sha256']))
        self.enterContext(patch.object(schedules.shared_failed, 'LEASE', lease))
        self.enterContext(patch.dict(schedules.shared_failed.PINS, {'claimed.json': digest(b'claim')}))
        pins = {f.spec.root: ('window', 20, digest(self.report.read_bytes()))}
        self.enterContext(patch.object(schedules, 'STUDIES', pins))
        jobs = [job for (_, job), in f.groups]
        self.enterContext(patch.object(schedules.heads, 'plan', return_value=(jobs, {})))
        self.group, = self.inventory()

    def inventory(self):
        return schedules.inventory(self.after, self.receipt, self.devices)

    def evidence(self, group=None):
        return schedules.evidence(group or self.group, self.fixture.store, self.guard)

    def test_four_schedules_and_all_protected_endpoints(self):
        with self.evidence() as (names, batches, proof, verify):
            self.assertEqual(proof[self.report.name], self.group.sha)
            (targets, protected, sizes), = batches
            self.assertEqual(sizes, {'0': 10, '1': 10})
            for slot, (name,) in enumerate(names):
                root = '.neural/'+name+'/'
                self.assertEqual(targets[str(slot)], {root+lane+'-workload.json': digest(lane.encode())
                                                     for lane in ('lane0', 'lane1')})
                saved = {root+'scratch.pt'}
                for lane in ('lane0', 'lane1'):
                    saved.update(root+f'{lane}/{n:04d}.ready.json' for n in range(40))
                    saved.update(root+f'{lane}/{n:04d}.pt' for n in (15, 19, 39))
                self.assertEqual(set(protected[str(slot)]), saved)
            verify()
            targets['0'].update(protected['0'])
            with self.assertRaisesRegex(ValueError, 'Changed schedule evidence'):
                verify()
        with self.assertRaisesRegex(ValueError, 'Expired schedule evidence'):
            verify()
        self.fixture.dispatch.assert_not_called()

    def test_reject_changed_claim_report_or_selection(self):
        f = self.fixture
        for path in (f.attempt/'claimed.json', f.attempt/'selection.json', self.report):
            data = path.read_bytes()
            path.write_bytes(data+b' ')
            with self.assertRaises(ValueError):
                self.inventory()
            path.write_bytes(data)
        with self.assertRaisesRegex(ValueError, 'Wrong schedule scope'):
            with self.evidence(replace(self.group, size=24)):
                self.fail('Accepted a forged group')
        (f.attempt/'sequence.json').touch()
        with self.assertRaisesRegex(ValueError, 'individual deployment'):
            self.inventory()

    def test_changed_terminal_r2_object_or_local_archive_blocks_reuse(self):
        f = self.fixture
        with self.evidence() as (_, _, _, verify):
            data = f.path.read_bytes()
            f.path.write_bytes(b'damaged')
            with self.assertRaisesRegex(ValueError, 'Changed schedule evidence'):
                verify()
            f.path.write_bytes(data)
        payload = f.archive._payload(json.loads(f.store.client.objects[f.archive._key(1)]))
        f.store.client.objects[payload] = b'changed'
        with self.assertRaisesRegex(ValueError, 'Changed R2 payload'):
            with self.evidence():
                self.fail('Accepted changed R2 object')
        f.dispatch.assert_not_called()


if __name__ == '__main__':
    unittest.main()
