"""Synthetic E803 handoffs. No network, credentials, instance or worker commands."""
from contextlib import chdir, contextmanager, redirect_stdout
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cost_space as space
import balance_plan
import interaction_plan
import mechanics_plan
import peer_follow
import shared_retry_plan


class Handoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(io.StringIO()))
        self.key = 'e'*64
        self.enterContext(patch.object(interaction_plan, 'LAUNCH', self.key))
        self.folder = interaction_plan.TARGET.absolute()/('attempt-'+'a'*32)
        self.after = space.cost.TARGET.absolute()/('attempt-'+'b'*32)
        for folder in (self.after, self.folder):
            (folder/'outbox').mkdir(parents=True)
            (folder/'claimed.json').write_bytes(b'ticket')
            (folder/'uploads.lock').touch()
            (folder/'outbox/uploads.lock').touch()
            (folder/'selection.json').write_text('{}')
        self.receipt = self.after.parent.parent/'lease.json'
        self.lease = dict(id=space.shared_failed.INSTANCE, gpu='fake')
        self.receipt.write_text(json.dumps(self.lease))
        self.devices = ['left', 'right']
        self.ssh = MagicMock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'pinned'
        self.budget = MagicMock()
        self.free = 6_410_000_000
        self.steps = []
        self.locks = []
        self.bases = [(p.TARGET.absolute(), p.LAUNCH)
                      for p in (space.cost, balance_plan, mechanics_plan, shared_retry_plan)]
        self.enterContext(patch.object(space.follow, 'pin_sequence', return_value='campaign'))
        self.enterContext(patch.object(space.follow, 'staging_bases', return_value=self.bases))
        self.enterContext(patch.object(space.follow, 'retirement_plan', return_value='spec'))
        self.enterContext(patch.object(space.shared_failed, 'captured', return_value=True))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.enterContext(patch.object(space.archived, 'ANCHOR', space.d.digest(self.after/'selection.json')))
        sha = space.d.digest(self.folder/'claimed.json')
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': sha}))
        token = dict(lease=self.lease, campaign='campaign', claimed=str(self.folder/'claimed.json'),
                     sha256=sha, host='pinned')
        self.receipt.with_suffix('.stream').write_text(json.dumps(token))
        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['unused'],
                          archives=lambda n, _: dict(scratch=n), devices=lambda *_: self.devices,
                          execute=lambda *_: str(self.free)))
        self.enterContext(patch.multiple(space.d.v, watching=lambda *_: True, project_deadline=lambda *_: 10**12))
        (self.folder/'campaign.log').write_text(f'dual plan {self.folder.parent.name} {self.key}\nattempt {self.folder}\n')
        for path in ('deployed.json', 'load.jsonl', 'outbox/uploads.json'):
            (self.after/path).touch()
        lines = [f'dual plan {space.cost.TARGET.name} {space.cost.LAUNCH}', 'attempt '+self.after.name]
        devices = []
        for job in space.cost.SEEDS:
            archive = self.after/(job+'.tar.gz')
            archive.write_bytes(job.encode())
            pin = space.d.digest(archive)
            lines.append(f'{job} completed 4 80 {pin} 1234')
            training = {k: dict(updates=40, games=17280) for k in ('lane0', 'lane1')}
            devices.append(dict(job=job, archive=pin, training=training))
        (self.after/'campaign.log').write_text('\n'.join(lines))
        self.report = dict(games_per_arm={'16': 6912, '40': 17280}, devices=devices)
        (self.after/space.REPORT).write_text(json.dumps(self.report))
        self.enterContext(patch.object(space.menu_cost_results, 'report', return_value=self.report))
        self.groups = [SimpleNamespace(project=name, launch=str(i)*64, size=row[1])
                       for i, (name, row) in enumerate(list(space.archived.STUDIES.items())[:2])]
        self.enterContext(patch.object(space.archived, 'inventory', return_value=self.groups))
        self.tapes = dict(launch=space.cost.LAUNCH, committed=False, files=480, batches=[{}, {}],
                          total_bytes=180_000_000)
        self.inputs = dict(launch=space.cost.LAUNCH, committed=False, total_bytes=2*space.LANE_BYTES,
                           slots={k: dict(files=644, missing=0, bytes=space.LANE_BYTES) for k in ('0', '1')},
                           seed=False)

    def prepare(self, guard=lambda: None):
        def apply(label, row, preview):
            self.steps.append((label, preview is not None))
            if preview is None:
                return row
            self.assertEqual(row, preview)
            self.assertEqual(json.loads((self.folder/(label+'.preview.json')).read_bytes()), preview)
            self.free += row['total_bytes']
            return dict(row, committed=True)

        def tapes(ssh, folder, key, store, *, devices, guard, report, preview=None):
            guard()
            self.assertEqual((folder, key, report), (self.after, space.cost.LAUNCH, self.after/space.REPORT))
            return apply(store+'.tapes', self.tapes, preview)

        def inputs(ssh, folder, key, store, *, seed, guard, preview=None):
            guard()
            self.assertEqual((folder, key, seed), (self.after, space.cost.LAUNCH, False))
            return apply(store+'.inputs', self.inputs, preview)

        def handoff(ssh, after, spec, store, devices, guard):
            guard()
            self.assertEqual((after, spec), (self.after, 'spec'))
            self.assertEqual(len(list(self.folder.glob('*.preview.json'))), 2)
            row = dict(total_bytes=4_630_000_000, committed=False)
            (after/'retire-window.intent.json').write_text(json.dumps(row))
            (after/'retire-window.done.json').write_text(json.dumps(dict(row, committed=True)))
            self.steps.append((store+'.weights', True))
            self.free += row['total_bytes']
            return row['total_bytes']

        @contextmanager
        def evidence(group, store, guard):
            guard()
            self.assertEqual(group.project, store)
            self.locks.append(store)
            try:
                yield store, [group.size], {}, guard
            finally:
                self.locks.pop()

        def schedules(ssh, launch, name, batches, proof, guard, preview):
            guard()
            self.assertEqual(self.locks, [name])
            row = dict(launch=launch, files=4, batches=batches, committed=False, total_bytes=batches[0])
            return apply(name+'.workloads', row, preview)

        with (patch.object(space.tapes, 'retire', tapes), patch.object(space.closed, 'closed_inputs', inputs),
              patch.object(space.retire_rounds, 'handoff', handoff), patch.object(space.archived, 'evidence', evidence),
              patch.object(space.tapes, '_retire', schedules)):
            space.prepare(self.ssh, self.folder, self.key, self.after, self.receipt, self.lease, self.devices,
                          None, guard, self.budget)

    def test_stop_on_measured_free_space_and_reattach_without_another_removal(self):
        self.prepare()
        self.assertEqual([name for name, committed in self.steps if committed],
                         ['cloud-cost-e803.weights', 'cloud-cost-e803.tapes', 'cloud-cost-e803.inputs',
                          'cloud-balance-e786.workloads', 'cloud-mechanics-e770.workloads'])
        self.assertLess(self.free-self.groups[1].size, space.MINIMUM)
        self.assertGreaterEqual(self.free, space.MINIMUM)
        self.assertFalse(self.locks)
        self.steps.clear()
        self.prepare()
        target = dict(key=self.key, attempt=self.folder.name, devices=self.devices)
        for path in ('staging.json', 'deployed.json'):
            (self.folder/path).write_text(json.dumps(target))
            self.prepare()
        self.assertFalse(self.steps)
        (self.folder/'cloud-cost-e803.inputs.done.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Unconfirmed'):
            self.prepare()

    def test_no_schedules_if_primary_release_suffices(self):
        self.free += 200_000_000
        self.prepare()
        self.assertFalse(any(name.endswith('.workloads') for name, _ in self.steps))

    def test_worker_inventory_cannot_bypass_a_missing_copy_or_insufficient_space(self):
        self.free = 1
        with self.assertRaisesRegex(RuntimeError, 'Insufficient eligible'):
            self.prepare()
        self.free = 6_410_000_000
        self.inputs['slots']['0']['missing'] = 1
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.prepare()
        self.assertFalse(any(committed for _, committed in self.steps))

    def test_reject_changed_report_delta_sources_and_lease(self):
        bases = self.bases.pop()
        with self.assertRaisesRegex(RuntimeError, 'delta sources'):
            self.prepare()
        self.bases.append(bases)
        (self.after/space.REPORT).write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'terminal report'):
            self.prepare()
        self.receipt.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'handoff'):
            self.prepare()
        self.assertFalse(self.steps)

    def test_refuse_partial_handoff_and_evidence_change_during_commit(self):
        def guard():
            if len(self.steps) >= 2:
                (self.after/space.REPORT).write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Changed evidence'):
            self.prepare(guard)
        self.assertFalse(any(committed for _, committed in self.steps))
        with self.assertRaisesRegex(RuntimeError, 'Inspect previous'):
            self.prepare()
        (self.folder/'staging.json').write_bytes(b'{}')
        with self.assertRaisesRegex(RuntimeError, 'retirement or deployment'):
            self.prepare()

    def test_successor_requires_both_cost_learner_archives(self):
        self.assertEqual(peer_follow.predecessor('interaction'), (space.cost.TARGET, space.cost.LAUNCH, space.REPORT))
        self.assertTrue(peer_follow.signed_off('interaction', self.after, space.REPORT))
        (self.after/'cost-a.tar.gz').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'two verified'):
            peer_follow.signed_off('interaction', self.after, space.REPORT)


if __name__ == '__main__':
    unittest.main()
