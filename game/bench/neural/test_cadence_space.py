"""E1304. Positive-screen admission and two-pass retirement on a mock worker."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cadence_follow as pilot
import cadence_space as s
from span_window import _bind
import test_unroll_space
import unroll_follow


class CadenceSpace(test_unroll_space.UnrollSpace):
    # The predecessor, its four bases and its exact retention protocol
    # are the same in both forks. Exercise the same interruption cases.
    _fixture = _bind(test_unroll_space.UnrollSpace.setUp, pilot=pilot, s=s)
    prepare = _bind(test_unroll_space.UnrollSpace.prepare, s=s)

    def setUp(self):
        self._fixture()
        self.report.return_value = dict(replication=dict(passes=True))
        self.proof.write_text(json.dumps(self.report.return_value))

    def test_negative_screen_and_exact_staging_bases_required(self):
        self.assertEqual([p.name for p, _ in self.bases], [s.space.SEQUENCE, s.space.ASCENT,
                                                          s.space.STITCH, s.space.REACH])
        for bases in (self.bases[:-1], self.bases[::-1], [*self.bases[:-1], (self.bases[-1][0], self.key)]):
            with patch.object(s.follow, 'staging_bases', return_value=bases), \
                    self.assertRaisesRegex(RuntimeError, 'staging bases'):
                self.prepare()
        self.report.return_value = dict(replication=dict(passes=False))
        with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
            self.prepare()
        self.proof.write_text(json.dumps(self.report.return_value))
        with self.assertRaisesRegex(ValueError, 'positive Sequence'):
            self.prepare()
        self.retire.assert_not_called()

    def test_mutually_exclusive_sequence_successors(self):
        pilot.decision(self.proof, self.report)
        with self.assertRaisesRegex(ValueError, 'Replicate Sequence'):
            unroll_follow.decision(self.proof, self.report)
        self.report.return_value = dict(replication=dict(passes=False))
        self.proof.write_text(json.dumps(self.report.return_value))
        unroll_follow.decision(self.proof, self.report)
        with self.assertRaisesRegex(ValueError, 'positive Sequence'):
            pilot.decision(self.proof, self.report)

    def test_invalid_or_stale_positive_cannot_create_attempt(self):
        with patch.object(pilot.prior, 'standalone') as claim, \
                patch.object(pilot.cadence_results, 'protocol') as protocol:
            protocol.return_value.launch = self.key
            for stored, computed in ((True, False), (True, 1), (1, 1), (None, None), (False, False)):
                self.report.return_value = dict(replication=dict(passes=computed))
                self.proof.write_text(json.dumps(dict(replication=dict(passes=stored))))
                with self.subTest(stored=stored, computed=computed), self.assertRaises(ValueError):
                    pilot.launch(self.folder, self.receipt, self.lease['id'], None, self.after, run=True)
            claim.assert_not_called()

    def test_gate_rechecks_admission_and_recomputes_on_reattachment(self):
        self.receipt.write_text(json.dumps(self.lease))
        args = (self.folder, self.receipt, self.key, self.lease['id'], self.after)
        with patch.object(pilot, 'inputs'), patch.object(pilot.prior, 'safe') as safe, \
                patch.object(pilot.peer, 'admit', return_value=False) as admit:
            pilot.gate(*args)
            safe.assert_called_once_with(self.receipt, self.lease, self.lease['id'])
            admit.assert_not_called()
            self.report.return_value = dict(replication=dict(passes=False))
            with self.assertRaisesRegex(ValueError, 'predecessor evidence'):
                pilot.gate(*args)
            self.report.return_value = dict(replication=dict(passes=True))
            with self.assertRaisesRegex(ValueError, 'admission expired'):
                pilot.gate(self.folder.parent/'new', *args[1:])
            admit.assert_called_once_with('cadence', self.receipt, self.lease)


if __name__ == '__main__':
    unittest.main()
