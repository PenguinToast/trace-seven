"""CPU-only checks for development run diagnostics, without loading a model."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from run_audit import OPPONENTS, annotate, candidate_index, jobs, summary


def attempt(action, *, turn=1, server='hq', kind='basic', success=False, **state):
    before = dict(turn=turn, clicks=4 - (action - 1) % 4, action=action,
                  grip=4, credits=3, corpCredits=4, tags=0, ice=1, roots=0,
                  rezzed=[dict(id='palisade', strength=2)], programs=[], advancement=0)
    before.update(state)
    return dict(turn=turn, server=server, kind=kind, success=success,
                outcome='success' if success else 'ice', before=before,
                after=dict(credits=1, clicks=before['clicks'] - 1),
                accesses=0, steals=0, stolenPoints=0, pointGain=0, flatline=False)


def result(*runs, capped=False):
    end = dict(step_cap=3000) if capped else dict(winner='corp', reason='points')
    return dict(outcome=end, audit=dict(runnerTurns=2, actions=8, runs=annotate(runs)))


class RunAuditTests(unittest.TestCase):
    def test_revisits_require_an_access_on_this_target_and_turn_even_if_another_run_intervened(self):
        rows = result(dict(attempt(1, server='remote1', success=True), accesses=1),
                      attempt(2, server='remote2', success=True),
                      attempt(3, server='remote1'), attempt(4, server='remote1'),
                      attempt(5, server='remote1', turn=2))
        self.assertEqual(summary([rows])['afterAccessByTarget']['remote']['runs'], 2)
        self.assertEqual(rows['audit']['runs'][3]['afterAccess'], 0)
        self.assertEqual(rows['audit']['runs'][3]['retry']['prior'], 2)

    def test_only_the_last_failure_on_this_turn_and_target_can_trigger_a_retry(self):
        attempts = [
            attempt(1), attempt(2, server='rd'), attempt(3, success=True),
            attempt(4), attempt(5, turn=2), attempt(6, turn=2, kind='event'),
            attempt(7, turn=2, success=True), attempt(8, turn=2),
        ]
        measured = annotate(attempts)
        self.assertEqual([i for i, x in enumerate(measured) if 'retry' in x], [2, 5, 6])
        self.assertEqual(measured[2]['retry']['prior'], 0)
        self.assertFalse(measured[2]['retry']['consecutive'])
        self.assertFalse(measured[5]['retry']['basic'])
        self.assertFalse(measured[6]['retry']['basic'])
        self.assertFalse(any('retry' in x for x in attempts))
        # A successful breach replacement with no actual accesses still resets retries.
        stats = summary([result(*attempts)])
        self.assertEqual(stats['basicRetries']['runs'], 1)
        self.assertEqual(stats['basicRetries']['accessed'], 0)
        self.assertEqual(stats['basicRetries']['successes'], 1)

    def test_public_changes_keep_click_spend_rez_and_real_resource_gains_distinct(self):
        first = attempt(1)
        immediate = result(first, attempt(2))
        improved = result(first, attempt(3, credits=5, programs=[dict(id='cleaver', strength=3)]))
        spent = result(attempt(1, rezzed=[]), attempt(2, corpCredits=2))
        stats = summary([immediate, improved, spent])
        self.assertEqual(stats['gamesWithBasicRetry'], 3)
        self.assertEqual(stats['unchanged']['runs'], 1)
        self.assertEqual(stats['nextActionUnchanged']['runs'], 1)
        self.assertEqual(stats['nextActionBasicRetries']['runs'], 2)
        self.assertEqual(stats['consecutiveBasicRetries']['runs'], 3)
        self.assertEqual(stats['onlyCorpSpent']['runs'], 1)
        self.assertEqual(stats['improvementCounts'], {'credits': 1, 'newProgram': 1, 'corpCredits': 1})
        change = improved['audit']['runs'][1]['retry']
        self.assertEqual((change['creditDelta'], change['creditsSinceStop']), (2, 4))

    def test_capped_games_are_counted_but_do_not_contribute_failures_or_rates(self):
        stats = summary([result(), result(attempt(1), attempt(2), capped=True)])
        self.assertEqual((stats['scheduled'], stats['complete'], stats['capped']), (2, 1, 1))
        self.assertEqual(stats['runnerTurns'], 2)
        self.assertEqual(stats['basicRetries']['runs'], 0)
        self.assertIsNone(stats['allRuns']['successRate'])
        self.assertIsNone(stats['retryFraction'])

    def test_job_and_export_indices_follow_the_two_split_control_layouts(self):
        for opponent in OPPONENTS:
            group = jobs(opponent, 23, 2)
            self.assertEqual([j['index'] for j in group], [23, 23, 24, 24])
            self.assertEqual([(j['corp'], j['runner']) for j in group],
                             [('net', opponent), (opponent, 'net')] * 2)
            self.assertEqual([candidate_index(opponent, i) for i in range(4)],
                             [1, 2, 4, 5] if opponent == 'hard' else [1, 3, 5, 7])


if __name__ == '__main__':
    unittest.main()
