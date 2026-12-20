"""Protect the boundary between incremental diagnostics and published training receipts."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from watch_recoveries import RecoveryMismatch, advance, cursors, publications, review_publications


A, B, C = ('a'*64, 'b'*64, 'c'*64)


def cleared(name, sha, markers, updates, terminal=False):
    return dict(archives={name: sha}, markers=markers, updates=updates, terminal=terminal,
                listener='listener', oracle='oracle', cursor='prefix-'+str(markers), failed=0)


class WatchRecoveries(unittest.TestCase):
    def test_report_both_jobs_in_one_poll_but_resume_only_passing_prefixes(self):
        latest = {'x': (B, False), 'y': (C, False)}
        seen = {'x': cleared('x', A, 4, 4)}
        bad = cleared('x', B, 6, 2) | dict(failed=2)
        del bad['cursor']
        good = cleared('y', C, 5, 5)
        check = Mock(side_effect=[bad, good])
        with self.assertRaisesRegex(RecoveryMismatch, 'failed for x$'):
            for name, result in review_publications(latest, seen, {}, check):
                seen[name] = result
        self.assertEqual(seen, {'x': cleared('x', A, 4, 4), 'y': good})
        check = Mock(side_effect=[bad, good | dict(failed=1, cursor=None)])
        with self.assertRaisesRegex(RecoveryMismatch, 'failed for x, y$'):
            list(review_publications(latest, {}, {'x': seen['x']}, check))
        self.assertEqual([c.args for c in check.call_args_list], [('x', 'prefix-4'), ('y', None)])

    def test_changed_publication_still_stops_immediately(self):
        check = Mock(return_value=cleared('x', C, 4, 4) | dict(failed=1))
        with self.assertRaisesRegex(ValueError, 'Publication changed'):
            list(review_publications({'x': (A, False), 'y': (B, False)}, {}, {}, check))
        check.assert_called_once_with('x', None)

    def test_restart_checks_even_an_unchanged_terminal_again_without_replaying_it(self):
        row = dict(cleared('x', A, 17, 3, True), attempt='one', job='x', cursor=C)
        raw = '{"job":"x","kind":"accepted"}\n' + json.dumps(row) + '\n{"cursor":'
        prior = cursors(raw, 'one', ['x', 'y'], 'listener', 'oracle')
        check = Mock(return_value=dict(row, updates=0))
        result = advance(prior['x'], 'x', (A, True), check, resuming=True)
        self.assertEqual(result['updates'], 0)
        check.assert_called_once_with('x', C)
        self.assertIsNone(advance(result, 'x', (A, True), check))
        with self.assertRaisesRegex(ValueError, 'terminal'):
            advance(result, 'x', (B, True), check, resuming=True)

    def test_resume_rejects_wrong_identity_or_missed_marker(self):
        row = dict(cleared('x', A, 3, 3), attempt='one', job='x', cursor=C)
        for change in (dict(attempt='two'), dict(listener='new'), dict(oracle='old'),
                       dict(job='y'), dict(failed=1), dict(cursor='short')):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, 'Unusable'):
                cursors(json.dumps(row | change)+'\n', 'one', ['x'], 'listener', 'oracle')
        prefix = json.dumps(row)+'\n'
        with self.assertRaisesRegex(ValueError, 'Noncontiguous'):
            cursors(prefix+json.dumps(row | dict(markers=8, updates=4))+'\n',
                    'one', ['x'], 'listener', 'oracle')

    def test_latest_committed_receipt_per_job_skips_transfer_noise_and_partial_line(self):
        raw = (f'alpha backed up 1 1 {A} 1.2\n'
               f'beta backed up 1 2 {B} 1.3\n'
               'ranges alpha 2 1 2 3 4 1.4\n'
               f'alpha backed up 2 18 {C} 1.5\n'
               f'alpha completed 3 18 {B} 1.6')
        self.assertEqual(publications(raw, ('alpha', 'beta')), {'alpha': (C, False), 'beta': (B, False)})
        self.assertEqual(publications(raw+'\n', ['alpha']), {'alpha': (B, True)})
        with self.assertRaisesRegex(ValueError, 'Invalid publication'):
            publications('alpha completed 3 18 truncated\n', ['alpha'])

    def test_no_repeated_review_and_terminal_archive_may_add_no_markers(self):
        check = Mock(side_effect=[cleared('x', A, 1, 1), cleared('x', B, 20, 19),
                                  cleared('x', C, 20, 0, True)])
        first = advance(None, 'x', (A, False), check)
        self.assertIsNone(advance(first, 'x', (A, False), check))
        second = advance(first, 'x', (B, False), check)
        check.assert_called_with('x', 'prefix-1')
        end = advance(second, 'x', (C, True), check)
        check.assert_called_with('x', 'prefix-20')
        with self.assertRaisesRegex(ValueError, 'terminal'):
            advance(end, 'x', (B, False), check)
        self.assertEqual(check.call_count, 3)

    def test_bad_evidence_never_moves_the_accepted_boundary(self):
        state = cleared('x', A, 4, 4)
        for changed in (dict(failed=1), dict(cursor=None), dict(updates=5), dict(oracle='changed'),
                        dict(listener='changed'), dict(archives={'x': C}), dict(terminal=True)):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                advance(state, 'x', (B, False), Mock(return_value=cleared('x', B, 6, 2) | changed))
        self.assertEqual(state, cleared('x', A, 4, 4))


if __name__ == '__main__':
    unittest.main()
