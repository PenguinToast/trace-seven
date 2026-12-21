"""Synthetic checks for E1134. Never open the training archives."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_replication as study


class TestReplication(unittest.TestCase):
    def test_protocol_fails_before_loading_data(self):
        with patch.object(study, 'load') as loader:
            pin = study.protocol()['protocol_sha256']
            with patch.object(study, 'MIN_ESS', 501):
                with self.assertRaisesRegex(ValueError, 'protocol'):
                    study.score(pin)
            with patch.object(study, 'E1133', '0'*64):
                with self.assertRaisesRegex(ValueError, 'procedure'):
                    study.score(pin)
            loader.assert_not_called()

    def test_no_labels_before_both_terminal_verifications(self):
        partial = dict(games=414720, devices=[dict(job='sweep-a', games=207360)])
        with patch.object(study.sweep, 'report', return_value=partial), \
                patch.object(study.tarfile, 'open') as tar, \
                patch.object(study.published_window, 'read') as read:
            with self.assertRaisesRegex(ValueError, 'completed streams'):
                study.load()
            read.assert_not_called()
            tar.assert_not_called()

    def test_reopened_publication_must_match_final_proof_and_old_prefix(self):
        name = 'sweep-a'
        window = dict(count=480, terminal=True, markers={})
        proof = dict(job=name, archive='verified',
                     window=dict(manifest=study.digest(study.sweep.window.encode(window))))
        with patch.object(study.frozen, 'verify_prefix') as verify:
            study.verify_terminal(name, proof, window, 'verified')
            verify.assert_called_once_with(window, name)
            for changes, sha in [({}, 'new'), ({'terminal': False}, 'verified'),
                                 ({'count': 478}, 'verified'), ({'markers': {'x': 'y'}}, 'verified')]:
                with self.assertRaisesRegex(ValueError, 'after verification'):
                    study.verify_terminal(name, proof, window | changes, sha)

    def test_schedule_excludes_first_half_and_lessons(self):
        decks = [dict(side='corp', format='open') for _ in range(240)]
        decks.append(dict(side='runner', format='open'))
        registrations = [[[i, 240]]*430+[[0, 0]]*2 for i in range(240)]
        _, rows, pairs = study.schedule(dict(decks=decks, registrations=registrations))
        self.assertEqual(len(rows), 120)
        np.testing.assert_array_equal(pairs[:, 0], np.repeat(np.arange(120, 240), 430))
        self.assertEqual(pairs[(study.CUT-study.START)*430, 0], 180)

    def test_primary_ranking_gates_and_secondary_likelihood(self):
        rounds = np.ones((2, 60, 3))
        rounds[:, :, :2] = -1
        diagnostics = [dict(direction=d, ess=[500, 500],
                            by_format={f: dict(contrast=.01) for f in study.FORMATS})
                       for d in study.DIRECTIONS]

        def passes():
            return study.decision(rounds, diagnostics)['pass_ranking']

        self.assertTrue(passes())
        for i in range(2):
            rounds[i, :, 2] = 0
            self.assertFalse(passes())
            rounds[i, :, 2] = 1
            for j, fmt in enumerate(study.FORMATS):
                diagnostics[i]['ess'][j] = 499
                self.assertFalse(passes())
                diagnostics[i]['ess'][j] = 500
                diagnostics[i]['by_format'][fmt]['contrast'] = 0
                self.assertFalse(passes())
                diagnostics[i]['by_format'][fmt]['contrast'] = .01
        rounds[:, 0, 2] = -45
        self.assertFalse(passes())


if __name__ == '__main__':
    unittest.main()
