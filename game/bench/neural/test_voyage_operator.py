"""Voyage handoff, scheduling and terminal verification on synthetic inputs."""
from contextlib import chdir
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_plan as previous
import circuit_delta
import circuit_panels
import curve_results
import paired_transcripts
import peer_follow
import stream_follow
import stream_space
import terminal_pair
import voyage_follow as handoff
import voyage_plan as plan
import voyage_results as reader
import voyage_window
from test_credit_route import package
import dual_queue


class Voyage(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        package(self.root, plan.jobs())
        self.enterContext(patch.multiple(plan, LAUNCH=dual_queue.plan(self.root)[1],
                                        PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_assignment_and_ordinary_scoring(self):
        jobs, files = stream_follow.pinned(self.root, plan.LAUNCH)
        self.assertEqual((jobs, tuple(p.name for p in files[2:])), (plan.jobs(), plan.WORKERS))
        self.assertIs(paired_transcripts.study(self.root.name), reader)
        self.assertIs(terminal_pair._reader(self.root/'attempt'), reader)
        self.assertEqual(curve_results.study_for(self.root).launch, plan.LAUNCH)
        self.assertIs(reader._device.func.__globals__['window'], voyage_window)
        self.assertIs(reader._device, reader._checked.__globals__['_device'])
        self.assertIs(reader._review, reader._device.func.__globals__['_review'])
        self.assertIs(reader._review, reader.progress.__globals__['_review'])
        self.assertIs(reader._inputs.__globals__['plan'], plan)
        self.assertEqual(reader.protocol().rounds, 240)
        field = circuit_panels.study(voyage=True)
        advance = circuit_panels.study(advance=True)
        self.assertEqual(field.initial_weights, advance.root/'weights')
        self.assertEqual(field.root.name, 'voyage-field-e1505')
        self.assertEqual(field.receipt, 'voyage.verified.json')
        self.assertIs(field.results, reader)
        self.assertEqual(field.plan.REFERENCE, advance.plan.REFERENCE)
        with self.assertRaises(ValueError):
            circuit_panels.study(advance=True, voyage=True)
        with patch.object(plan, 'PLAN', '0'*64), self.assertRaisesRegex(RuntimeError, 'sealed voyage'):
            stream_follow.pinned(self.root, plan.LAUNCH)

    def test_handoff_cannot_skip_verification_or_replace_a_lane(self):
        with patch.object(plan.parents, 'REPORT', None), patch.object(plan.api, 'build') as publish:
            with self.assertRaisesRegex(ValueError, 'terminal'):
                plan.build(preview=True)
            publish.assert_not_called()
        self.assertIs(plan.predecessor, previous)
        launch, base, paths = circuit_delta._route(False, False, 'voyage')
        self.assertEqual((launch, base), (previous.LAUNCH, plan.parents.INPUTS))
        self.assertEqual(set(paths), {p for _, _, p in plan.paths()})
        for name, lane, path in plan.paths():
            self.assertTrue(paths[path].endswith(f'/advance-{name[-1]}/{lane}/0239.pt'))
        receipt = self.root/'lease.json'
        receipt.write_text('{}')
        parent = previous.TARGET.absolute()/plan.parents.ATTEMPT
        parent.mkdir(parents=True)
        folder = self.root/('attempt-'+'3'*32)
        instance = handoff.space.shared_failed.INSTANCE
        pin = dict(sha256=plan.parents.SELECTION, plan=previous.LAUNCH)
        with patch.object(stream_follow, 'predecessor', return_value=pin) as check, patch.object(
                stream_follow, 'check_bases', return_value=[(parent.parent, previous.LAUNCH)]) as bases:
            with self.assertRaisesRegex(ValueError, 'handoff'):
                handoff.contract(folder, receipt, instance, self.root)
            check.assert_not_called()
            proof, verify = handoff.contract(folder, receipt, instance, parent)
            self.assertEqual(proof, parent/'advance.verified.json')
            self.assertIs(verify, handoff.previous.report)
            bases.return_value = [(parent.parent, plan.LAUNCH)]
            with self.assertRaisesRegex(ValueError, 'deployment source'):
                handoff.contract(folder, receipt, instance, parent)
            pin['sha256'] = 'f'*64
            with self.assertRaisesRegex(ValueError, 'selection'):
                handoff.contract(folder, receipt, instance, parent)
        proof.write_bytes(b'{"games":414720}')
        with patch.object(handoff, 'contract', return_value=(proof, lambda _: dict(games=1))), \
                patch.object(handoff, 'inputs') as verify:
            with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
                handoff.gate(folder, receipt, plan.LAUNCH, instance, parent)
            verify.assert_not_called()
        self.assertFalse(folder.exists())

    def test_transfer_and_storage_limits(self):
        self.assertEqual(stream_space.upload_limit(self.root.name), 2_000_000_000)
        receipt = self.root/'lease.json'
        lease = {'hourly_limit': 1.2}
        with patch.object(peer_follow.follow.d.v, 'project_deadline', side_effect=[0, 1e12, 1e12]), \
                patch.object(peer_follow.follow.d.v, 'day_reservation') as reserve, \
                patch.object(peer_follow, 'room', side_effect=[9_999_999_999, 10_000_000_000]):
            self.assertFalse(peer_follow.admit('voyage', receipt, lease))
            self.assertFalse(peer_follow.admit('voyage', receipt, lease))
            reserve.assert_not_called()
            self.assertTrue(peer_follow.admit('voyage', receipt, lease))
            self.assertEqual(reserve.call_args.args[-2:], (300, 1.2))
            self.assertEqual(reserve.call_args.kwargs, {'gpus': 2})


if __name__ == '__main__':
    unittest.main()
