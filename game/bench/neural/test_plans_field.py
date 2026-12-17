"""Development-only field matching and conservative Runner plan accounting."""
from types import SimpleNamespace
import unittest

from plans import Triples
from plans_field import ARMS, FIELD, LANES, LIMIT, check_result, paired, report, results


def sample(index, lane, opponent, *, event=True):
    driver = Triples(SimpleNamespace(remaining=[3]), [dict(index=index, runner='net', corp=opponent)]*3,
                     'test-development', {})
    if event:
        driver.events[0] = dict(stratum='unrezzed', follow='forced-run', sampled=0, install=1, attack=2)
    game = dict(steps=70, reason='points', winner='corp', corp='a', runner='b',
                lists=['1'*16, '2'*16], schedule=['dev-corp-1-a', 'dev-runner-2-b'])
    games = [dict(game, i=i, winner='runner' if event and arm == 'install' else 'corp')
             for i, arm in enumerate(ARMS)]
    return driver, games


def field(n=2):
    return [next(results(*sample(i, lane, opponent, event=i == 0), lane, opponent))
            for lane in LANES for opponent in FIELD for i in range(n)]


class FieldTest(unittest.TestCase):
    def test_full_field_keeps_ineligible_and_canceled_plans_separate_from_hard(self):
        rows = field()
        for row in rows:
            if row['opponent'] == 'hard':
                row['install']['winner'] = 'corp'
            elif row['opponent'] == 'past' and row['event']:
                row['event']['follow'] = 'site-changed'
        summary = report(rows, 2)
        self.assertEqual(summary['candidate_games'], 48)
        self.assertFalse(summary['blocked_by_caps'])
        for group in summary['lanes'].values():
            transfer = group['transfer']
            self.assertEqual(transfer['all']['games'], 6)
            self.assertEqual(transfer['all']['install_vs_baseline']['pp'], 50.)
            self.assertEqual(transfer['eligible']['install_vs_baseline']['pp'], 100.)
            self.assertEqual(transfer['fallback'], 1)
            self.assertEqual(transfer['rates'], dict(eligible=.5, executed=2/6, changed=.5))
            self.assertEqual(transfer['visible']['games'], 0)
            self.assertEqual(transfer['unrezzed']['games'], 3)
            self.assertEqual(group['hard']['all']['install_vs_baseline']['pp'], 0.)

    def test_explicit_caps_survive_driver_and_uneven_caps_block_interpretation(self):
        driver, games = sample(0, 'scratch', 'medium')
        driver.events[0]['follow'] = None
        for key in ('winner', 'reason'):
            del games[2][key]
        games[2].update(steps=LIMIT, step_cap=LIMIT, turns=47)
        row, = results(driver, games, 'scratch', 'medium')
        self.assertEqual(row['install']['turns'], 47)
        self.assertEqual(row['event']['follow'], 'step-cap')
        for patch in [dict(turns=0), dict(steps=12), dict(step_cap=6000),
                      dict(winner='runner'), dict(winner=None)]:
            with self.assertRaises(ValueError):
                check_result(dict(games[2], **patch))
        rows = field()
        rows[0] = row
        # Equal totals on different deals are still differential censoring.
        rows[1]['baseline'] = dict(row['install'])
        summary = report(rows, 2)
        self.assertTrue(summary['blocked_by_caps'])
        lane = summary['lanes']['scratch']['medium']
        self.assertEqual(lane['all']['caps'], dict(baseline=1, attack=0, install=1))
        self.assertEqual(len(lane['differential_caps']), 2)
        self.assertEqual(lane['all']['install_vs_baseline']['tied'], 2)

    def test_rejects_duplicate_missing_or_mismatched_deals_and_non_dev_names(self):
        rows = field()
        for changed in (rows[1:], [rows[1], *rows[1:]], [dict(rows[0], runner='other'), *rows[1:]],
                        [dict(rows[0], lists=['3'*16, '4'*16]), *rows[1:]],
                        [dict(rows[0], schedule=['other-corp-1-a', 'dev-runner-2-b']), *rows[1:]]):
            with self.assertRaises(ValueError):
                report(changed, 2)
        driver, games = sample(0, 'scratch', 'past')
        games[1]['corp'] = 'other'
        with self.assertRaises(ValueError):
            list(results(driver, games, 'scratch', 'past'))

    def test_bootstrap_resamples_openings_with_all_correlated_opponents_together(self):
        origin = [dict(index=i, baseline=dict(winner='corp'), install=dict(winner='runner' if i < 14 else 'corp'))
                  for i in range(28)]
        single = paired(origin, 'install', 'baseline')
        pooled = paired(origin*3, 'install', 'baseline')
        self.assertEqual(pooled['gained'], 42)
        self.assertEqual(pooled['deals'], 28)
        self.assertEqual(pooled['interval95'], single['interval95'])
        self.assertNotIn('interval95', paired(origin[:10], 'install', 'baseline'))


if __name__ == '__main__':
    unittest.main()
