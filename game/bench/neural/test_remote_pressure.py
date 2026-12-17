"""The Runner can skip a remote, repeat a run or access another site."""
from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from remote_pressure import compare, game_counts
from scorecard import evaluate
from test_scorecard import fixtures


def site(i, attempts, accesses, steals):
    return dict(server='remote'+str(i), ice=2, advancement=1, attempts=attempts,
                accesses=accesses, steals=steals, stolenPoints=2*steals)


def receipt(turn, sites, following=None):
    return dict(turn=turn, sites=sites, clicks=4, first=dict(kind='run', server='remote1'), nextCorp=following)


class PressureTest(unittest.TestCase):
    def test_denominator_includes_skips_and_distinguishes_redirects_and_repeat_runs(self):
        following = dict(complete=True, scores=1, servers=['remote2'])
        turns = [receipt(1, []), receipt(2, [site(2, 0, 0, 0)], following),
                 receipt(3, [site(1, 2, 0, 0), site(2, 0, 1, 1)], dict(following, complete=False)),
                 receipt(4, [site(1, 2, 2, 1)])]
        out = game_counts(dict(winner='runner', runAudit=dict(opportunities=turns)))
        self.assertEqual(out, Counter(games=1, wins=1, main_turns=4, eligible=3, immediate=2, attempted=2,
                                     accessed=2, stole=2, points=4, declared_and_accessed=1,
                                     access_without_declaration=1, following=1, next_score=1, next_site_score=1))
        with self.assertRaises(ValueError):
            game_counts(dict(winner='runner', runAudit=dict(opportunities=turns+turns)))

    def test_per_game_points_include_games_without_an_opportunity_and_cluster_by_deal(self):
        pair = dict(net=Counter(points=2), hard=Counter())
        empty = dict(net=Counter(), hard=Counter())
        report = compare([[pair]*3, [empty]*3])
        self.assertEqual(report['per_game']['points']['delta'], 1)
        self.assertAlmostEqual(report['per_game']['points']['paired95'][0], 1-1.959964, places=6)
        self.assertIsNone(report['per_game']['wins']['paired95'])

    def test_refuse_mixed_or_missing_receipts_including_controls(self):
        rows = list(fixtures(2, cached=True))
        rows[1]['run_audit'] = True
        with self.assertRaisesRegex(ValueError, 'run audit'):
            evaluate(rows)
        rows[1]['outcome']['runAudit'] = dict(opportunities=[], runs=[])
        with self.assertRaisesRegex(ValueError, 'Mixed settings'):
            evaluate(rows)
