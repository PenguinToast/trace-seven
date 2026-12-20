"""Synthetic E770 handoffs. No SSH commands, worker code or object store."""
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
import after_mechanics_space as space


class Handoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(io.StringIO()))
        self.successor = SimpleNamespace(TARGET=Path('.neural/cloud-next'), LAUNCH='f'*64)
        self.after = space.previous.TARGET.absolute()/('attempt-'+'a'*32)
        self.folder = self.successor.TARGET.absolute()/('attempt-'+'b'*32)
        for folder in (self.after, self.folder):
            (folder/'outbox').mkdir(parents=True)
            (folder/'claimed.json').write_bytes(b'ticket')
            (folder/'campaign.log').touch()
            (folder/'outbox/uploads.lock').touch()
            (folder/'uploads.lock').touch()
        self.history = {n: self.folder.parent.parent/n/('attempt-'+'c'*32) for n in space.mechanics_space.HISTORY}
        self.receipt = self.folder.parent.parent/'lease.json'
        self.receipt.write_text('{}')
        self.lease = dict(id=5, gpu='test')
        self.devices = ['left', 'right']
        self.ssh = MagicMock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'pinned'
        self.budget = MagicMock()
        self.enterContext(patch.object(space.shared_failed, 'captured', return_value=True))
        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['unused'],
                          archives=lambda n, _: dict(scratch=n), devices=lambda *_: self.devices,
                          execute=lambda *_: str(self.free)))
        self.enterContext(patch.multiple(space.d.v, watching=lambda *_: True, project_deadline=lambda *_: 10**12))
        self.free = 6_105_000_000
        self.steps = []
        self.missing_seeds = False
        self.wrong_lane = False
        self.tapes = dict(launch=space.previous.LAUNCH, committed=False, files=480,
                          batches=[{}, {}], total_bytes=179_756_740)
        self.inputs = dict(launch=space.previous.LAUNCH, committed=False, seed=False, total_bytes=697_113_574,
                           slots={k: dict(files=644, missing=0, bytes=348_556_787) for k in ('0', '1')})

    def test_preflight_requires_original_receipts_and_reserved_delta_sources(self):
        prior = sha256(b'ticket').hexdigest()
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': prior}))
        token = dict(lease=self.lease, campaign='selected', claimed=str(self.folder/'claimed.json'), sha256=prior)
        self.receipt.with_suffix('.stream').write_text(json.dumps(token))
        (self.folder/'selection.json').touch()
        (self.folder/'campaign.log').write_text(f'dual plan cloud-next {self.successor.LAUNCH}\nattempt {self.folder}\n')
        selection = json.dumps(dict(plan=space.previous.LAUNCH, after=dict(attempt='attempt-'+'c'*32))).encode()
        (self.after/'selection.json').write_bytes(selection)
        self.enterContext(patch.object(space, 'SELECTION', sha256(selection).hexdigest()))
        (self.after/'deployed.json').write_text(json.dumps(dict(
            key=space.previous.LAUNCH, attempt=self.after.name, devices=self.devices)))
        for label in ('cloud-range-e712.workloads', 'cloud-shared-e763.inputs',
                      'cloud-shared-e763.tapes', 'cloud-span-e542.workloads'):
            (self.after/(label+'.done.json')).write_bytes(b'done')
        self.enterContext(patch.object(space, 'HANDOFF', sha256(b'done'*4).hexdigest()))
        for folder in self.history.values():
            folder.mkdir(parents=True)
            for name in ('selection.json', 'claimed.json', 'deployed.json'):
                (folder/name).touch()
        report = self.after/'mechanics.verified.json'
        report.write_text('{}')
        for path in ('load.jsonl', 'outbox/uploads.json', 'mechanics-a.tar.gz', 'mechanics-b.tar.gz'):
            (self.after/path).touch()
        bases = [(folder.parent, '') for folder in [self.after, *list(self.history.values())[:3]]]
        self.enterContext(patch.object(space.follow, 'staging_bases', return_value=bases))
        self.enterContext(patch.object(space.follow, 'pin_sequence', return_value='selected'))
        self.enterContext(patch.object(space.mechanics_space, '_closed', return_value=self.history))
        self.enterContext(patch.object(space.mechanics_results, 'report', return_value={}))

        def preflight():
            return space.preflight(self.folder, self.successor.LAUNCH, self.after, self.receipt, self.lease,
                                   self.devices, successor=self.successor)
        self.assertEqual(preflight()[:2], (token, self.history))
        report.write_text('{"changed":true}')
        with self.assertRaisesRegex(RuntimeError, 'terminal report'):
            preflight()
        report.write_text('{}')
        bases[-1] = (space.tiling_plan.TARGET.absolute(), '')
        with self.assertRaisesRegex(RuntimeError, 'staging window'):
            preflight()

    def release(self, guard=lambda: None):
        stamps = {self.receipt: space.tapes._stamp(self.receipt)}
        self.enterContext(patch.object(space, 'preflight', return_value=(dict(host='pinned'), self.history, stamps)))
        self.enterContext(patch.object(space.follow, 'retirement_plan', return_value='study'))

        def response(store, kind, row, preview):
            label = store+'.'+kind
            self.steps.append((label, preview is not None))
            if preview is None:
                return row
            self.assertEqual(json.loads((self.folder/(label+'.preview.json')).read_bytes()), row)
            self.assertEqual(preview, row)
            self.free += row['total_bytes']
            return dict(row, committed=True)

        predecessor, _, _, _, _, seeds, _, _ = space._inventory(self.successor)
        report_name = 'balance' if predecessor is space.balance_plan else 'mechanics'

        def tapes(ssh, folder, key, store, *, devices, guard, report, preview=None):
            guard()
            self.assertEqual((folder, key, report), (self.after, predecessor.LAUNCH,
                                                     self.after/(report_name+'.verified.json')))
            return response(store, 'tapes', self.tapes, preview)

        def inputs(ssh, folder, key, store, *, seed, guard, preview=None):
            guard()
            if not seed:
                self.assertEqual(folder, self.after)
                return response(store, 'inputs', self.inputs, preview)
            self.assertEqual(folder, self.history[store])
            (plan, n, size), = [x for x in seeds if x[0].TARGET.name == store]
            self.assertEqual(key, plan.LAUNCH)
            slots = {k: dict(files=0, bytes=0, missing=n) for k in ('0', '1')}
            if self.missing_seeds:
                size = 0
            else:
                slots['inputs'] = dict(files=1, bytes=size, missing=0)
            if self.wrong_lane:
                slots['0']['files'] = 1
            return response(store, 'seed', dict(launch=key, seed=True, slots=slots,
                                                committed=False, total_bytes=size), preview)

        def schedules(ssh, past, study, store, devices, guard, preview=None):
            guard()
            self.assertEqual(past, self.history[store])
            plan, _, size, _ = study
            row = dict(launch=plan.LAUNCH, files=4, batches=[{}], committed=False, total_bytes=4*size)
            return response(store, 'workloads', row, preview)

        def handoff(ssh, after, spec, store, devices, guard):
            guard()
            self.assertEqual((after, spec), (self.after, 'study'))
            self.assertEqual(len(list(self.folder.glob('*.preview.json'))), 2)
            self.steps.append((store+'.weights', True))
            self.free += 4_631_660_000
            return 4_631_660_000

        if predecessor is space.balance_plan:
            import readout_space

            def readout(ssh, past, devices, guard, preview=None):
                guard()
                self.assertEqual(past, self.history['cloud-readout-e593'])
                self.assertEqual(devices, self.devices)
                return response(past.parent.name, 'inputs',
                                dict(committed=False, total_bytes=readout_space.TOTAL_BYTES), preview)

            self.enterContext(patch.object(readout_space, 'retire', readout))
        self.enterContext(patch.object(space.tapes, 'retire', tapes))
        self.enterContext(patch.object(space.closed, 'closed_inputs', inputs))
        self.enterContext(patch.object(space, '_schedules', schedules))
        self.enterContext(patch.object(space.retire_rounds, 'handoff', handoff))
        return space.release(self.ssh, self.folder, self.successor.LAUNCH, self.after, self.receipt,
                             self.lease, self.devices, None, guard, self.budget, successor=self.successor)

    def test_cost_keeps_new_delta_bases_and_reclaims_failed_measurement_inputs(self):
        import menu_cost_plan
        self.successor = menu_cost_plan
        self.after = space.balance_plan.TARGET.absolute()/self.after.name
        self.history[space.previous.TARGET.name] = self.after
        self.tapes['launch'] = space.balance_plan.LAUNCH
        self.inputs.update(launch=space.balance_plan.LAUNCH, total_bytes=697_132_178,
                           slots={k: dict(files=644, missing=0, bytes=348_566_089) for k in ('0', '1')})
        self.free = 5_856_686_080
        self.assertGreaterEqual(self.release(), space.MINIMUM)
        self.assertEqual([name for name, yes in self.steps if yes], [
            'cloud-balance-e786.weights', 'cloud-balance-e786.tapes', 'cloud-balance-e786.inputs',
            'cloud-readout-e593.inputs', 'cloud-range-e712.seed', 'cloud-baseline-e565.workloads',
            'cloud-phase-e556.workloads'])

    def test_stop_at_actual_space_even_if_more_copies_are_eligible(self):
        self.assertGreaterEqual(self.release(), space.MINIMUM)
        self.assertEqual([name for name, yes in self.steps if yes], [
            'cloud-mechanics-e770.weights', 'cloud-mechanics-e770.tapes', 'cloud-mechanics-e770.inputs',
            'cloud-tiling-e599.seed', 'cloud-union-e606.seed', 'cloud-encoder-e631.seed',
            'cloud-tiling-e599.workloads', 'cloud-shared-e763.workloads'])
        self.assertLess(self.free-4*space.SCHEDULES[1][2], space.MINIMUM)

    def test_no_earlier_workspaces_touched_if_not_needed(self):
        self.free += 500_000_000
        self.release()
        self.assertTrue(all(n.startswith('cloud-mechanics-e770.') for n, _ in self.steps))

    def test_absent_seeds_never_authorize_deleting_a_lane(self):
        self.missing_seeds = True
        self.release()
        self.assertFalse(any(n.endswith('.seed') and done for n, done in self.steps))
        self.assertGreaterEqual(self.free, space.MINIMUM)

    def test_seed_retirement_rejects_missing_proof_of_drained_lanes(self):
        self.wrong_lane = True
        with self.assertRaisesRegex(RuntimeError, 'unexpected lane'):
            self.release()
        self.assertFalse(any(n.endswith('.seed') and done for n, done in self.steps))

    def test_partial_primary_inventory_stops_before_any_commit(self):
        self.inputs['slots']['0']['missing'] = 1
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.release()
        self.assertFalse(any(done for _, done in self.steps))

    def test_staging_while_checking_copies_blocks_commit(self):
        def guard():
            if len(self.steps) >= 2:
                (self.folder/'staging.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'staging'):
            self.release(guard)
        self.assertFalse(any(done for _, done in self.steps))

    def test_schedule_scope_cannot_include_an_endpoint_or_uncommitted_file(self):
        plan, _, size, _ = space.SCHEDULES[0]
        job = plan.jobs()[0]
        device = dict(archive='digest', window=dict(manifest='pin'))
        files = {f'lane{i}-workload.json': range(size) for i in (0, 1)}
        hashes = {name: plan.WORKLOADS[job['name']+'-'+name[4]] for name in files}
        hashes['window.json'] = 'pin'
        self.enterContext(patch.object(space.heads, 'read_archive', return_value=(files, hashes)))
        self.enterContext(patch.object(space.retire_rounds, '_window_targets',
                                      return_value=({'unscored.pt': 'unused'}, {'saved.pt': 'keep'})))
        targets, keep = space._schedule_files(None, job, device, plan, size, 'digest')
        self.assertEqual(set(targets), {job['outputs'][0]+'/'+name for name in files})
        self.assertEqual(keep, {'saved.pt': 'keep'})
        hashes['lane1-workload.json'] = 'changed'
        with self.assertRaisesRegex(RuntimeError, 'archived bytes'):
            space._schedule_files(None, job, device, plan, size, 'digest')


if __name__ == '__main__':
    unittest.main()
