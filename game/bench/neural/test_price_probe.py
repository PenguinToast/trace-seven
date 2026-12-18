import copy
import unittest

from price_probe import BUDGETS, FUNDING_ARMS, completed, report


def position(offset):
    event = dict(turn=11, clicks=2, stratum='visible', ice=1, credits=3+offset, site='remote1',
                 sampled=1, attack=1, credit=0, follow='sampled-run')
    row = dict(index=5, event=event, lists=['a', 'b'])
    games = []
    for arm in FUNDING_ARMS:
        won = arm != 'baseline'
        result = dict(winner='runner' if won else 'corp')
        row[arm] = result.copy()
        games.append(dict(result, exercise=dict(variant='installed', breaker='cleaver', guard='palisade',
                                                required=3, turn=11, attacked=True, broke=won,
                                                stole=won, wonFirstTurn=won)))
    return row, games


class PriceTests(unittest.TestCase):
    def test_reject_interrupted_opening_changed_guards_and_missing_results(self):
        for change in ('opening', 'guard', 'winner'):
            row, games = position(-1)
            if change == 'opening':
                row['event']['clicks'] = 1
            elif change == 'guard':
                games[1]['exercise']['guard'] = 'ping'
            else:
                games[2]['winner'] = None
            with self.assertRaises(ValueError):
                list(completed(games, [row], -1, FUNDING_ARMS))

    def test_budget_comparisons_require_the_same_registered_deal_and_price(self):
        row = dict(index=5)
        for name, offset in BUDGETS.items():
            entry, games = position(offset)
            row[name], = completed(games, [entry], offset, FUNDING_ARMS)
        summary = report([row], FUNDING_ARMS)['short']
        self.assertEqual(summary['credit_only_vs_baseline']['terminal']['gained'], 1)
        self.assertEqual(summary['funded_vs_credit_only']['first_turn']['tied'], 1)
        for key, value in [('lists', ['b', 'a']), ('required', 2)]:
            bad = copy.deepcopy(row)
            bad['exact'][key] = value
            self.assertRaises(ValueError, report, [bad], FUNDING_ARMS)
        row['spare']['event']['credits'] += 1
        self.assertRaises(ValueError, report, [row], FUNDING_ARMS)
