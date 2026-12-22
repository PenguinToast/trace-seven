"""E851 to E859 handoff with synthetic receipts and no remote operations."""
from contextlib import chdir, redirect_stdout
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_plan as prior
import circuit_results
import stream_space as space


def previews():
    base = dict(launch=prior.LAUNCH, committed=False, seed=False)
    inputs = dict(base, slots={s: dict(files=659, bytes=479_308_298, missing=0) for s in ('0', '1')},
                  total_bytes=958_616_596)
    batches = [dict(base, slots={s: dict(files=144, bytes=55_000_000, missing=0) for s in ('0', '1')},
                    total_bytes=110_000_000) for _ in range(10)]
    # A disputed game carries its additional committed histories.
    batches[3]['slots']['1']['files'] += 3
    tapes = dict(launch=prior.LAUNCH, committed=False, files=2883, batches=batches, total_bytes=1_100_000_000)
    return dict(tapes=tapes, inputs=inputs)


class GrowHandoff(unittest.TestCase):
    def test_closed_pair_includes_exact_repairs_and_both_private_packages(self):
        import grow_plan as grow
        evidence = previews()
        inputs, tapes = evidence['inputs'], evidence['tapes']
        for row in (inputs, tapes, *tapes['batches']):
            row['launch'] = grow.LAUNCH
        inputs.update(slots={s: dict(files=665, bytes=367_047_668, missing=0) for s in '01'},
                      total_bytes=734_095_336)
        tapes['batches'][3]['slots']['1']['files'] -= 1
        tapes['batches'][0]['slots']['0']['bytes'] -= 5_182_569
        tapes['batches'][0]['total_bytes'] -= 5_182_569
        tapes.update(files=2882, total_bytes=1_094_817_431)
        space.inventory(evidence, grow)
        # Even self-consistent totals cannot authorize another file.
        for name in ('inputs', 'tapes'):
            changed = deepcopy(evidence)
            item = changed[name]
            if name == 'inputs':
                for slot in item['slots'].values():
                    slot['bytes'] += 1
                item['total_bytes'] += 2
            else:
                item['batches'][3]['slots']['1']['files'] += 1
                item['files'] += 1
            with self.assertRaises(RuntimeError):
                space.inventory(changed, grow)

    def test_mixed_rejects_substituted_selection_and_training_proof(self):
        import mixed_follow as mixed
        folder = Path('work')/space.MIXED/'attempt'
        proof = Path('grow.verified.json')
        for selected, result in (('wrong', space.GROW_REPORT), (space.MIXED_SELECTION, 'wrong')):
            with patch.object(space.d, 'digest', side_effect=[selected, result]), \
                    patch.object(mixed, 'contract', return_value=(proof, None)), \
                    self.assertRaises(RuntimeError):
                space.scope(folder, mixed.plan.LAUNCH, None, None, 123, verify_archive=False)


class SparseHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(io.StringIO()))
        target = SimpleNamespace(TARGET=Path('.neural/cloud-relay-e859'), PLAN='c'*64, LAUNCH='d'*64)
        self.enterContext(patch.dict(sys.modules, relay_plan=target))
        self.after = prior.TARGET.absolute()/space.CIRCUIT_ATTEMPT
        self.folder = target.TARGET.absolute()/('attempt-'+'b'*32)
        self.key = target.LAUNCH
        for p in (self.after, self.folder):
            (p/'outbox').mkdir(parents=True)
            (p/'uploads.lock').touch()
            (p/'outbox/uploads.lock').touch()
            (p/'selection.json').write_text('{}')
        for f in ('deployed.json', 'outbox/uploads.json', 'circuit-a.tar.gz', 'circuit-b.tar.gz'):
            (self.after/f).touch()
        (self.folder/'claimed.json').touch()
        (self.folder/'campaign.log').write_text(f'dual plan {target.TARGET.name} {self.key}\nattempt {self.folder}\n')
        self.receipt = self.after/'lease.json'
        self.lease = dict(id=space.shared_failed.INSTANCE, gpu='test')
        self.receipt.write_text(json.dumps(self.lease))
        self.receipt.with_suffix('.stream').write_text(json.dumps(dict(lease=self.lease, host='pinned')))
        self.enterContext(patch.object(space, 'CIRCUIT_SELECTION', space.d.digest(self.after/'selection.json')))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.enterContext(patch.object(space.owner, '_owner'))
        self.enterContext(patch.object(space.d.v, 'watching', return_value=True))
        self.ssh = Mock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'pinned'
        self.devices = ['left', 'right']
        self.report = self.after/'circuit.verified.json'
        self.report.write_text('{"games":414720}')
        self.enterContext(patch.object(circuit_results, 'report', return_value=dict(games=414720)))
        self.rows = previews()
        self.free = 9_000_000_000 - sum(r['total_bytes'] for r in self.rows.values())
        self.calls = []
        self.enterContext(patch.multiple(space.d, credentials=lambda *_: ['fake'], devices=lambda *_: self.devices,
                          execute=lambda *_: str(self.free), archives=lambda name, _: dict(scratch=name)))
        self.enterContext(patch.object(space.follow, 'retirement_plan', side_effect=AssertionError('old plan')))
        self.enterContext(patch.object(space.retire_rounds, 'handoff', side_effect=AssertionError('weights')))
        self.enterContext(patch.object(space.retire_tapes, 'retire', self.retire))
        self.enterContext(patch.object(space.retire_sequence, 'closed_inputs', self.retire))

    def retire(self, ssh, folder, launch, store, *, guard, preview=None, **kwargs):
        guard()
        self.assertEqual((folder, launch, store), (self.after, prior.LAUNCH, prior.TARGET.name))
        tapes = 'report' in kwargs
        self.assertEqual(kwargs, dict(report=self.report, devices=self.devices) if tapes else dict(seed=False))
        label = 'tapes' if tapes else 'inputs'
        self.calls.append((label, preview is not None))
        if preview is None:
            return self.rows[label]
        self.assertEqual(self.rows[label], preview)
        self.assertEqual(len(list(self.folder.glob('*.preview.json'))), 2)
        self.free += preview['total_bytes']
        return dict(preview, committed=True)

    def prepare(self):
        space.prepare(self.ssh, self.folder, self.key, self.after, self.receipt, self.lease,
                      self.devices, None, lambda: None, Mock())

    def test_previews_pay_for_the_live_reserve_and_both_uploads_once(self):
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(self.folder.parent.name), 9_000_000_000)
        self.free -= 1
        with self.assertRaisesRegex(RuntimeError, 'Insufficient eligible'):
            self.prepare()
        self.assertEqual(self.calls, [('tapes', False), ('inputs', False)])
        self.assertFalse(list(self.folder.glob('*.preview.json')))
        self.free += 1
        self.prepare()
        self.assertEqual(self.calls[2:], [('tapes', False), ('inputs', False), ('tapes', True), ('inputs', True)])
        (self.folder/'staging.json').touch()
        self.prepare()
        self.assertEqual(len(self.calls), 6)
        (self.after/'outbox/uploads.json').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'Changed stream space'):
            self.prepare()

    def test_reject_changed_archive_report_and_selection_before_preview(self):
        self.report.write_text('{"games":69120}')
        with self.assertRaisesRegex(RuntimeError, 'Changed streaming predecessor'):
            self.prepare()
        (self.after/'selection.json').write_text('{"different":1}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.prepare()
        self.assertFalse(self.calls)

    def test_unsealed_or_interrupted_handoff_cannot_trigger_retirement(self):
        with patch.object(sys.modules['relay_plan'], 'PLAN', None):
            with self.assertRaisesRegex(RuntimeError, 'Expected sealed relay'):
                self.prepare()
        (self.after/'retire-window.intent.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'online E851 retirement'):
            self.prepare()
        self.assertFalse(self.calls)

    def test_reject_missing_repair_inflated_free_space_or_shared_seed(self):
        for field, change in [('files', 2880), ('total_bytes', 1_300_000_000), ('batches', [])]:
            broken = deepcopy(self.rows)
            broken['tapes'][field] = change
            with self.assertRaises(RuntimeError):
                space.inventory(broken, prior)
        self.rows['inputs']['seed'] = True
        with self.assertRaisesRegex(RuntimeError, 'input copies'):
            self.prepare()


if __name__ == '__main__':
    unittest.main()
