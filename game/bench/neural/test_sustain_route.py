"""E1148. Test the independent Age lease and four Sweep starting points offline."""
from contextlib import chdir
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_plan as age
import age_results
import closed_generations
import peer_follow as peer
import stream_follow as follow
import stream_space as space
import sustain_parents as parents
import sustain_plan as plan
import sustain_results as reader
from test_credit_route import package
import sweep_plan as sweep


class SustainRoute(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        root = plan.TARGET.absolute()
        Path('bun').write_bytes(b'\x7fELFruntime')
        package(root, plan.jobs())
        self.enterContext(patch.multiple(plan, LAUNCH=space.d.plan(root)[1],
                                         PLAN=plan.fingerprint(plan.read_plan(root))))
        self.folder = root/('attempt-'+'1'*32)
        self.folder.mkdir(parents=True)
        self.after = age.TARGET.absolute()/space.AGE_ATTEMPT
        self.origin = sweep.TARGET.absolute()/space.SWEEP_ATTEMPT
        for path, pin in [(self.after, 'AGE_SELECTION'), (self.origin, 'SWEEP_SELECTION')]:
            path.mkdir(parents=True)
            selection = path/'selection.json'
            selection.write_bytes(path.name.encode())
            self.enterContext(patch.object(space, pin, space.d.digest(selection)))
        self.receipt = self.after/'lease.json'
        self.receipt.write_bytes(b'lease')
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.proof = self.after/'age.verified.json'
        self.proof.write_text('{"games":69120}')
        self.age_report = self.enterContext(patch.object(age_results, 'report', return_value={'games': 69120}))

        # Stand in for the expensive verification of both complete terminal archives.
        self.starts = {job: {lane: dict(checkpoint=parents.digest((job+lane).encode()))
                             for lane in parents.LANES} for job in plan.SEEDS}
        raw = parents.canonical(dict(parents=self.starts))
        (root/'origins.json').write_bytes(raw)
        self.seal = self.enterContext(patch.object(parents, 'seal', return_value=(raw, {})))
        self.enterContext(patch.object(parents, 'decode', return_value=deepcopy(self.starts)))
        sealed = (dict(origins=parents.digest(raw)), SimpleNamespace(parents=self.starts), {})
        self.enterContext(patch.object(plan, '_sealed', return_value=sealed))
        self.report = self.enterContext(patch.object(reader, 'report', return_value={'games': 414720}))

    def scope(self, verify=True):
        return space.scope(self.folder, plan.LAUNCH, self.after, self.receipt, space.shared_failed.INSTANCE,
                           verify_archive=verify)

    def test_verified_handoff_replays_sweep_only_after_age_approval(self):
        expected = age.TARGET, age.LAUNCH, self.proof.name
        self.assertEqual(peer.predecessor('sustain'), expected)
        self.assertEqual(self.scope(False), (age, self.proof.name))
        self.seal.assert_not_called()
        self.age_report.assert_not_called()
        self.assertTrue(peer.signed_off('sustain', self.after, self.proof.name))
        self.proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'predecessor proof'):
            peer.signed_off('sustain', self.after, self.proof.name)
        with self.assertRaisesRegex(RuntimeError, 'predecessor result'):
            self.scope()
        self.seal.assert_not_called()
        self.proof.write_text('{"games":69120}')
        self.scope()
        self.seal.assert_called_once_with(self.origin)
        self.seal.side_effect = ValueError('Unreviewed terminal evidence')
        with self.assertRaisesRegex(ValueError, 'Unreviewed terminal'):
            self.scope()
        (self.origin/'selection.json').write_bytes(b'new selection')
        with self.assertRaisesRegex(RuntimeError, 'E1100 training attempt'):
            self.scope()
        (self.after/'selection.json').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.scope(False)

    def test_unrelated_optimizers_and_changed_origins_block_staging(self):
        for pair in self.starts.values():
            for lane in pair.values():
                with patch.dict(lane, checkpoint='d'*64), self.assertRaisesRegex(RuntimeError, 'E1100 optimizer'):
                    self.scope()
        (self.folder.parent/'origins.json').write_bytes(b'unrelated parents')
        with self.assertRaisesRegex(RuntimeError, 'E1100 optimizer'):
            self.scope()

    def test_admission_receipts_and_reattachment(self):
        with (patch.object(peer.time, 'time', return_value=100),
              patch.object(space.d.v, 'project_deadline', side_effect=[4000, 4001, 4001]),
              patch.object(peer, 'room', side_effect=[9_999_999_999, 10_000_000_000]),
              patch.object(space.d.v, 'day_reservation') as reserve):
            for ok in (False, False, True):
                self.assertIs(peer.admit('sustain', self.receipt, dict(hourly_limit=1)), ok)
            reserve.assert_called_once_with(self.receipt.parent.parent.parent, 100, 300, 1, gpus=2)
        jobs, files = follow.pinned(self.folder.parent, plan.LAUNCH)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        with patch.object(plan, 'PLAN', 'e'*64), self.assertRaisesRegex(RuntimeError, 'sealed sustain'):
            follow.pinned(self.folder.parent, plan.LAUNCH)
        publish = follow.terminal_reporter(self.folder)
        self.assertEqual(publish(), {'games': 414720})
        proof = self.folder/'sustain.verified.json'
        self.assertEqual(json.loads(proof.read_bytes()), {'games': 414720})
        self.report.return_value = {'games': 0}
        with self.assertRaisesRegex(RuntimeError, 'Changed sustain proof'):
            publish()
        self.assertEqual(json.loads(proof.read_bytes()), {'games': 414720})

    def test_only_age_intermediates_can_retire_on_low_space_and_before_staging(self):
        with self.assertRaisesRegex(RuntimeError, 'guarded E1148'):
            follow.retirement_plan(self.after, (), age.LAUNCH)
        with self.assertRaisesRegex(RuntimeError, 'already retires'):
            follow.retirement_plan(self.folder, (), plan.LAUNCH)
        devices = ['A', 'B']
        for path in (self.after, self.folder):
            (path/'claimed.json').write_bytes(b'claim')
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': space.d.digest(self.folder/'claimed.json')}))
        (self.folder/'selection.json').write_bytes(b'next')
        (self.after/'deployed.json').write_text(json.dumps(dict(key=age.LAUNCH, devices=devices, attempt=self.after.name)))
        (self.after/'outbox').mkdir()
        (self.after/'outbox/uploads.json').write_bytes(b'journal')
        for job in age.SEEDS:
            (self.after/(job+'.tar.gz')).write_bytes(b'archive')
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(plan.TARGET.name), 9_000_000_000)
        args = Mock(), self.folder, self.after, devices, None, Mock(), Mock()
        store = SimpleNamespace(bucket=closed_generations.BUCKET)
        with (patch.object(space.d, 'execute', return_value='9000000000') as free,
              patch.object(space.d, 'credentials', return_value=('test',)) as secret,
              patch.object(space.d, 'archives', return_value={'scratch': store}) as storage,
              patch.object(space.retire_rounds, 'handoff', side_effect=RuntimeError('before dispatch')) as retire):
            space.sustain_space(*args)
            secret.assert_not_called()
            free.return_value = '8000000000'
            with self.assertRaisesRegex(RuntimeError, 'before dispatch'):
                space.sustain_space(*args)
            storage.assert_called_once_with(age.TARGET.name, 'test')
            self.assertEqual(retire.call_args.args[1:4], (self.after, age_results.protocol(), store))
            self.assertEqual(retire.call_args.kwargs, dict(minimum_bytes=1_000_000_000))
            (self.after/'retire-window.intent.json').touch()
            with self.assertRaisesRegex(RuntimeError, 'Unsafe local evidence'):
                self.scope(False)
            (self.folder/'staging.json').touch()
            with self.assertRaisesRegex(RuntimeError, 'Unexpected sustain staging'):
                space.sustain_space(*args)
            retire.assert_called_once()


if __name__ == '__main__':
    unittest.main()
