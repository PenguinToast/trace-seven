"""The scoring diagnostic may change only an observed, affordable move."""
from types import SimpleNamespace
import unittest

import numpy as np

from plans_field import results
from score_plans import ARMS, Triples, follow, propose, summarize

PRINTS = {7: 'offworld_office', 8: 'vulnerability_audit'}


def situation(*, clicks=2, credits=2, counters=2, card=7, fresh=False, kind=5, turn=4, others=0):
    state = np.zeros(48, dtype='<i2')
    state[[2, 3, 5, 6, 23]] = [turn, 2 if kind == 5 else 3, credits, clicks, 4]
    board = np.zeros((1+others, 32), dtype='<i2')
    board[:, [0, 1, 2, 3, 7, 19, 22]] = [card, 16, 4, 1, counters, int(fresh), 4]
    actions = np.zeros((2, 36), dtype='<i2')
    actions[0, 1] = 1
    actions[1, :3] = [card, kind, 1]
    return np.concatenate(([len(board), 2, -1, 0], state, board.ravel(), actions.ravel(),
                           [-1]*len(board))).astype('<i2')


class ScorePlans(unittest.TestCase):
    def test_require_exact_clicks_and_one_eligible_legal_advance(self):
        for config in (dict(credits=1), dict(clicks=3), dict(card=12), dict(others=1),
                       dict(kind=6), dict(card=8, fresh=True), dict(counters=1)):
            self.assertIsNone(propose(situation(**config), 0, PRINTS))
        self.assertIsNone(propose(situation(), 1, PRINTS))
        self.assertEqual(propose(situation(), 0, PRINTS)['left'], 1)

    def test_changed_target_or_unaffordable_followup_returns_control(self):
        for config in (dict(credits=0), dict(card=8), dict(turn=5), dict(others=1)):
            event = propose(situation(), 0, PRINTS)
            self.assertEqual(follow(situation(counters=3, clicks=1, **config), 0, PRINTS, event), 0)
            self.assertEqual(event['extra'], 0)
            self.assertIsNotNone(event['status'])

    def test_all_three_trajectories_and_corp_win_sign_survive_reporting(self):
        replies = []
        driver = Triples(SimpleNamespace(remaining=[3], send=lambda _, r: replies.append(r)),
                         [dict(index=0, corp='net', runner='past')]*3, 'dev', PRINTS)

        def send(ids, row):
            driver.pending[0] = [dict(i=i, side='corp', row=row.tobytes()) for i in ids]
            driver.send(0, [0]*len(ids))

        send([2, 0, 1], situation())
        send([1, 2], situation(clicks=1, counters=3))
        send([2], situation(clicks=0, counters=4, kind=6))
        self.assertEqual(replies, [[1, 0, 1], [0, 1], [1]])
        games = [dict(i=i, steps=40, reason='points', winner='corp' if i == 2 else 'runner',
                      lists=['1'*16, '2'*16], corp='a', runner='b',
                      schedule=['dev-corp-1-a', 'dev-runner-2-b']) for i in range(3)]
        row, = results(driver, games, 'imitation', 'past', ARMS)
        self.assertEqual(row['event']['status'], 'score-selected')
        summary = summarize([row])
        self.assertEqual(summary['all']['finish_vs_baseline']['gained'], 1)
        self.assertEqual(summary['all']['score_selected'], dict(baseline=0, advance=0, finish=1))

    def test_divergent_policy_draws_stop_the_paired_test(self):
        driver = Triples(SimpleNamespace(remaining=[3]), [dict(index=0)]*3, 'dev', PRINTS)
        driver.pending[0] = [dict(i=i, side='corp', row=situation().tobytes()) for i in range(3)]
        with self.assertRaisesRegex(ValueError, 'Divergent'):
            driver.send(0, [0, 1, 0])
