"""Line uses the Voyage resource limits, with independent archives and evidence."""
from contextlib import chdir
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
import dual_queue
import gate_activity
import line_follow as handoff
from line_follow import follow, peer, plan, previous, line_results, space
import paired_transcripts
import retire_tapes
import terminal_pair
from test_credit_route import package


class Handoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        package(self.root, plan.jobs())
        self.enterContext(patch.multiple(plan, LAUNCH=dual_queue.plan(self.root)[1],
                                        PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_separate_reports_even_with_unchanged_voyage_names(self):
        jobs, files = follow.pinned(self.root, plan.LAUNCH)
        self.assertEqual((jobs, tuple(p.name for p in files[2:])), (plan.jobs(), plan.WORKERS))
        self.assertIs(paired_transcripts.study(self.root.name), line_results)
        self.assertIs(terminal_pair._reader(self.root/'attempt'), line_results)
        self.assertEqual(curve_results.study_for(self.root).launch, plan.LAUNCH)
        self.assertEqual(retire_tapes._training_reader(self.root.name), (line_results, 'line.verified.json'))
        self.assertEqual(retire_tapes._training_reader(previous.plan.TARGET.name), (previous, 'voyage.verified.json'))
        self.assertEqual(gate_activity.course(self.root.name)[:2], (line_results, 'line'))
        with self.assertRaisesRegex(RuntimeError, 'sealed line'):
            follow.pinned(self.root, previous.plan.LAUNCH)

    def test_handoff_requires_verified_predecessor_before_claim(self):
        receipt = self.root/'lease.json'
        receipt.write_text('{}')
        parent = plan.original.TARGET.absolute()/handoff.ATTEMPT
        parent.mkdir(parents=True)
        folder = self.root/('attempt-'+'3'*32)
        instance = space.shared_failed.INSTANCE
        pin = dict(sha256=handoff.SELECTION, plan=plan.original.LAUNCH)
        with patch.object(follow, 'predecessor', return_value=pin), patch.object(
                follow, 'check_bases', return_value=[(parent.parent, plan.original.LAUNCH)]) as bases:
            with self.assertRaisesRegex(ValueError, 'handoff'):
                handoff.contract(folder, receipt, instance, self.root)
            proof, verify = handoff.contract(folder, receipt, instance, parent)
            self.assertEqual(proof, parent/'voyage.verified.json')
            self.assertIs(verify, previous.report)
            bases.return_value = [(parent.parent, plan.LAUNCH)]
            with self.assertRaisesRegex(ValueError, 'deployment source'):
                handoff.contract(folder, receipt, instance, parent)
            pin['sha256'] = 'f'*64
            with self.assertRaisesRegex(ValueError, 'selection'):
                handoff.contract(folder, receipt, instance, parent)
        proof.write_bytes(b'{"games":414720}')
        with (patch.object(handoff, 'contract', return_value=(proof, lambda _: dict(games=1))),
              patch.object(handoff, 'inputs') as checked):
            with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
                handoff.gate(folder, receipt, plan.LAUNCH, instance, parent)
            checked.assert_not_called()
        self.assertFalse(folder.exists())

    def test_no_short_job_budget_or_smaller_transfer_reserve(self):
        self.assertEqual(space.upload_limit(self.root.name), 2_000_000_000)
        receipt = self.root/'lease.json'
        lease = {'hourly_limit': 1.2}
        with (patch.object(follow.d.v, 'project_deadline', side_effect=[0, 1e12, 1e12]),
              patch.object(follow.d.v, 'day_reservation') as reserve,
              patch.object(peer, 'room', side_effect=[9_999_999_999, 10_000_000_000])):
            self.assertFalse(peer.admit(handoff.ADMISSION, receipt, lease))
            self.assertFalse(peer.admit(handoff.ADMISSION, receipt, lease))
            reserve.assert_not_called()
            self.assertTrue(peer.admit(handoff.ADMISSION, receipt, lease))
            self.assertEqual(reserve.call_args.args[-2:], (300, 1.2))
            self.assertEqual(reserve.call_args.kwargs, {'gpus': 2})


if __name__ == '__main__':
    unittest.main()
