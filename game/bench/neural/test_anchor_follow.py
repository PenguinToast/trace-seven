"""E1010. Only the assigned E991 report can hand off the retained lease."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_plan as plan
import anchor_results as results
import credit_live_plan as prior
import credit_results
import peer_follow as peer
import stream_follow as follow


class ReplayHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.after = prior.TARGET.absolute()/('attempt-'+'a'*32)
        self.folder = plan.TARGET.absolute()/('attempt-'+'b'*32)
        self.after.mkdir(parents=True)
        self.folder.mkdir(parents=True)

    def test_training_waits_for_reproducible_terminal_evidence(self):
        project, key, report = peer.predecessor('anchor')
        self.assertEqual((project, key, report), (prior.TARGET, prior.LAUNCH, 'credit.verified.json'))
        self.assertFalse(peer.signed_off('anchor', self.after, report))
        finished = dict(games=414720, terminal=True)
        path = self.after/report
        with patch.object(credit_results, 'report', return_value=finished):
            path.write_text(json.dumps(dict(finished, terminal=False)))
            with self.assertRaisesRegex(RuntimeError, 'predecessor proof'):
                peer.signed_off('anchor', self.after, report)
            path.write_text(json.dumps(finished))
            self.assertTrue(peer.signed_off('anchor', self.after, report))

    def test_reconnect_checks_manifest_and_keeps_the_registered_result_reader(self):
        with patch.object(plan, 'read_plan', return_value=({}, [], {})):
            with self.assertRaisesRegex(RuntimeError, 'sealed anchor'):
                follow.pinned(self.folder.parent, plan.LAUNCH)
        with patch.object(results, 'report', return_value={'games': 69120}):
            publish = follow.terminal_reporter(self.folder)
        with patch.object(results, 'report', side_effect=AssertionError('changed reader')):
            self.assertEqual(publish(), {'games': 69120})
            self.assertEqual(json.loads((self.folder/'anchor.verified.json').read_bytes()), {'games': 69120})


if __name__ == '__main__':
    unittest.main()
