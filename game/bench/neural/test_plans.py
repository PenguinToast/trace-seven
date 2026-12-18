from types import SimpleNamespace
import unittest

import numpy as np

from plans import Triples, breaker_types, follow, fund, propose, report, unpack

BREAKERS = {7: (2,), 8: (0,)}


def menu(installed=False):
    state = np.zeros(48, dtype='<i2')
    state[[0, 1, 2, 3, 13, 14, 23]] = [1, 1, 5, 2, 6, 2-int(installed), 5]
    board = np.zeros((8, 32), dtype='<i2')
    board[0, :2], board[1, :2] = [7, 6], [8, 6]
    for i in (2, 5):
        ordinal = 4 if i == 2 else 5
        board[i, [1, 2, 4, 5, 7, 8, 13]] = [14, ordinal, 1, 1, 2, int(i == 2), 1]
        board[i+1, [1, 2, 3, 21]] = [15, ordinal, 1, i+1]
        board[i+2, [1, 2, 3, 7, 21]] = [16, ordinal, 1, 2, i+1]
    board[3, [0, 5, 25]] = [9, 1, 1]  # a rezzed sentry
    moves = [[0, 1, 0, 0], [0, 3, 0, 3], [7, 4, 1, 0], [8, 4, 2, 0], [0, 3, 0, 6]]
    if installed:
        # Board pointers and action indices both change on the new menu.
        board = np.roll(board, -1, axis=0)
        board[-1, 1] = 13
        board[board[:, 21] > 0, 21] -= 1
        moves = [[0, 3, 0, 5], [0, 1, 0, 0], [0, 3, 0, 2]]
    actions = np.zeros((len(moves), 36), dtype='<i2')
    actions[:, :4] = moves
    return np.asarray([8, len(moves), -1, 0, *state, *board.flat, *actions.flat, *([-1]*8)], dtype='<i2')


class CandidateTests(unittest.TestCase):
    def test_credit_plan_uses_only_a_legal_run_on_an_unknown_advanced_root(self):
        row = menu()
        state, board, moves = unpack(row)
        board[4, 0] = 23  # advancement on a remembered card
        board[5, 18] = 2
        event = fund(row, 'seed')
        self.assertEqual((event['attack'], event['credit'], event['prior_stops']), (4, 0, 2))
        self.assertEqual(event['stratum'], 'unrezzed')
        self.assertEqual(follow(event, row, 2), 2)
        self.assertEqual(event['follow'], 'no-credit-gain')
        for array, key, value in [(board, (7, 7), 0), (board, (5, 13), 0), (board, (5, 5), 0),
                                  (state, 14, 1), (moves, (0, 1), 2), (moves, (4, 6), 2)]:
            old, array[key] = array[key], value
            self.assertIsNone(fund(row, 'seed'))
            array[key] = old
        event = fund(row, 'seed')
        state[13] += 1
        board[6, 5] = 1  # newly rezzed ice
        self.assertEqual(follow(event, row, 2), 2)
        self.assertEqual(event['follow'], 'site-changed')

    def test_public_subtypes_and_real_grip_actions(self):
        catalog = {k: dict(type='program', subtypes=['icebreaker', k])
                   for k in ('killer', 'ai', 'decoder')}
        catalog['other'] = dict(type='program', subtypes=['fracter'])
        self.assertEqual(breaker_types(list(catalog), catalog), {1: (2,), 2: (0, 1, 2), 3: (1,)})
        row = menu()
        event = propose(row, BREAKERS, 'x')
        self.assertEqual((event['stratum'], event['attack'], event['install']), ('visible', 1, 2))
        _, board, moves = unpack(row)
        # A different visible subtype now matches a different physical grip card.
        board[3, [23, 25]] = [1, 0]
        self.assertEqual(propose(row, BREAKERS, 'x')['install'], 3)
        moves[4, 1] = 1
        moves[3, 2] = 1  # stale source
        self.assertIsNone(propose(row, BREAKERS, 'x'))
        moves[3, 2] = 2
        board[3, 19] = 2  # suppressed
        self.assertIsNone(propose(row, BREAKERS, 'x'))

    def test_unrezzed_is_separate_and_never_uses_ice_type(self):
        row = menu()
        state, board, actions = unpack(row)
        board[3, [24, 25]] = [1, 0]
        event = propose(row, BREAKERS, 'x')
        self.assertEqual((event['stratum'], event['attack']), ('unrezzed', 4))
        board[6, 23:26] = 1
        self.assertEqual(propose(row, BREAKERS, 'x'), event)
        state[14] = 1
        self.assertIsNone(propose(row, BREAKERS, 'x'))
        state[14] = 2
        actions[4, 6] = 2
        self.assertIsNone(propose(row, BREAKERS, 'x'))
        row[-1] = 4
        self.assertRaises(ValueError, propose, row, BREAKERS, 'x')

    def test_follow_rechecks_the_same_site_at_next_main_action_only(self):
        event = propose(menu(), BREAKERS, 'x')
        row = menu(True)
        state, board, actions = unpack(row)
        state[3] = 6
        self.assertEqual(follow(event, row, 1), 1)
        self.assertIsNone(event['follow'])
        state[3] = 2
        self.assertEqual(follow(event, row, 1), 2)
        self.assertEqual(event['follow'], 'forced-run')
        self.assertEqual(follow(event, row, 1), 1)
        for target, key, value, reason in [
            (state, 2, 6, 'turn-ended'), (state, 14, 0, 'no-click'),
            (board, (7, 1), 8, 'install-unconfirmed'), (board, (3, 7), 0, 'site-changed'),
            (actions, (2, 1), 1, 'no-unique-run')]:
            event = propose(menu(), BREAKERS, 'x')
            old, target[key] = target[key], value
            self.assertEqual(follow(event, row, 1), 1)
            self.assertEqual(event['follow'], reason)
            target[key] = old
            self.assertEqual(follow(event, row, 1), 1)


class DriverTests(unittest.TestCase):
    def setUp(self):
        self.sent = []
        driver = SimpleNamespace(remaining=[3], send=lambda w, a: self.sent.append(a))
        self.triples = Triples(driver, [dict(index=9)]*3, 'test', BREAKERS)

    def batch(self, ids, side='runner', installed=False):
        self.triples.pending[0] = [dict(i=i, side=side, row=menu(installed).tobytes()) for i in ids]

    def test_credit_only_preserves_the_same_history_through_the_next_draw(self):
        self.triples = Triples(self.triples.driver, [dict(index=9)]*3, 'test', {},
                               credit_first=True, credit_only=True)
        self.batch([2, 0, 1])
        self.triples.send(0, [2]*3)
        self.assertEqual(self.sent[-1], [0, 2, 0])
        self.batch([2, 1], 'corp')
        self.assertRaises(ValueError, self.triples.send, 0, [0, 1])
        self.batch([2, 1], 'corp')
        self.triples.send(0, [1, 1])
        self.assertEqual(self.sent[-1], [1, 1])
        row = menu()
        unpack(row)[0][13:15] = [7, 1]
        self.triples.pending[0] = [dict(i=i, side='runner', row=row.tobytes()) for i in [2, 1]]
        self.triples.send(0, [0, 0])
        self.assertEqual(self.sent[-1], [self.triples.events[0]['attack'], 0])
        win = dict(lists=['a', 'b'], winner='runner', steps=120)
        loss = dict(win, winner='corp')
        result = report(list(self.triples.results([loss, win, loss])))['all']
        self.assertEqual(result['credit_only_vs_baseline']['pp'], 100)
        self.assertEqual(result['funded_vs_credit_only']['pp'], -100)

    def test_credit_plan_is_separate_from_baseline_and_installation(self):
        self.triples = Triples(self.triples.driver, [dict(index=9)]*3, 'test', {}, credit_first=True)
        self.batch([2, 0, 1])
        self.triples.send(0, [2]*3)
        attack = self.triples.events[0]['attack']
        self.assertEqual(self.sent[-1], [0, 2, attack])
        next_row = menu()
        state, _, _ = unpack(next_row)
        state[13:15] = [7, 1]
        self.triples.pending[0] = [dict(i=i, side='runner', row=next_row.tobytes()) for i in [2, 0]]
        self.triples.send(0, [0, 0])
        self.assertEqual(self.sent[-1], [attack, 0])
        self.batch([2])
        self.triples.send(0, [0])
        self.assertEqual(self.sent[-1], [0])
        win = dict(lists=['a', 'b'], winner='runner', steps=120)
        loss = dict(win, winner='corp')
        row, = self.triples.results([loss, loss, win])
        result = report([row])
        self.assertEqual(result['all']['wins'], {'baseline': 0, 'attack': 0, 'funded': 1})
        self.assertEqual(result['higher_credits']['funded_vs_attack']['gained'], 1)
        self.assertEqual(result['low_credits']['deals'], 0)
        self.assertRaises(ValueError, report, [row, dict(row, index=10, install=win)])

    def test_branch_independent_of_draw_then_change_only_install_arm(self):
        self.batch([2, 0, 1])
        self.triples.send(0, [0, 0, 0])  # the baseline chose a credit
        self.assertEqual(self.sent[-1], [2, 0, 1])
        self.batch([2], 'corp')
        self.triples.send(0, [1])
        self.assertEqual(self.sent[-1], [1])
        for _ in range(2):
            self.batch([2, 1], installed=True)
            self.triples.send(0, [1, 0])
        self.assertEqual(self.sent[-2:], [[2, 0], [1, 0]])

    def test_prefix_protects_both_seats_and_requires_whole_triples(self):
        self.batch([0, 1, 2], 'corp')
        self.assertRaises(ValueError, self.triples.send, 0, [0, 1, 0])
        self.batch([1, 2, 0])
        self.triples.pending[0][1]['row'] = menu(True).tobytes()
        self.assertRaises(ValueError, self.triples.send, 0, [0]*3)
        self.batch([2, 1])
        self.assertRaises(ValueError, self.triples.send, 0, [0]*2)
        self.assertFalse(self.sent)

    def start_install_comparison(self, sampled=0):
        self.triples = Triples(self.triples.driver, [dict(index=9)]*3, 'test', BREAKERS, install_only=True)
        self.batch([2, 0, 1])
        self.triples.send(0, [sampled]*3)
        self.assertEqual(self.sent[-1], [2, sampled, 2])

    def test_both_install_then_only_the_plan_changes_the_second_click(self):
        self.start_install_comparison()
        self.batch([2, 1], 'corp')
        self.triples.send(0, [1, 1])
        self.assertEqual(self.sent[-1], [1, 1])
        self.batch([2, 1], installed=True)
        self.triples.send(0, [1, 1])
        self.assertEqual(self.sent[-1], [2, 1])
        self.batch([2], installed=True)
        self.triples.send(0, [0])
        self.assertEqual(self.sent[-1], [0])
        win = dict(lists=['a', 'b'], winner='runner', steps=120)
        loss = dict(win, winner='corp')
        row, = self.triples.results([loss, loss, win])
        summary = report([row])['all']
        self.assertEqual(summary['wins'], {'baseline': 0, 'install_only': 0, 'install': 1})
        self.assertEqual(summary['install_vs_install_only']['gained'], 1)
        self.assertEqual(summary['install_only_vs_baseline']['pp'], 0.)
        self.assertNotIn('attack', row)
        self.assertRaises(ValueError, report, [row, dict(row, index=10, attack=win)])

    def test_install_history_matches_until_override_and_without_an_override(self):
        self.start_install_comparison()
        self.batch([2, 1], 'corp')
        self.assertRaises(ValueError, self.triples.send, 0, [0, 1])
        self.batch([1], installed=True)
        self.assertRaises(ValueError, self.triples.send, 0, [0])
        self.batch([1, 2], installed=True)
        self.triples.send(0, [2, 2])
        win = dict(lists=['a', 'b'], winner='runner', steps=120)
        loss = dict(win, winner='corp')
        self.assertRaises(ValueError, list, self.triples.results([loss, win, loss]))
        row, = self.triples.results([loss, win, win])
        self.assertEqual(row['event']['follow'], 'sampled-run')
        self.start_install_comparison(sampled=2)
        self.batch([1, 2], installed=True)
        self.triples.send(0, [0, 0])
        self.assertRaises(ValueError, list, self.triples.results([loss, win, win]))
        row, = self.triples.results([loss, loss, win])
        self.assertEqual(row['event']['follow'], 'forced-run')

    def test_unchanged_and_failed_second_clicks_stay_in_denominator(self):
        win = dict(lists=['a', 'b'], winner='runner', steps=120)
        loss = dict(win, winner='corp')
        self.assertRaises(ValueError, list, self.triples.results([win, win, loss]))
        none, = self.triples.results([win, win, win])
        self.batch([0, 1, 2])
        self.triples.send(0, [0]*3)
        row, = self.triples.results([win, loss, win])
        result = report([none, dict(row, index=10)])
        self.assertEqual(result['all']['follow'], {'game-ended': 1})
        self.assertEqual(result['visible']['fallback'], 1)
        self.assertEqual(result['all']['install_vs_attack']['pp'], 50)
        self.assertEqual(result['eligible_only']['install_vs_attack']['pp'], 100)
        self.assertNotIn('interval95', result['all']['install_vs_attack'])
        self.assertRaises(ValueError, report, [row, row])
        self.assertNotIn('wins', report([dict(row, attack=dict(winner=None))])['all'])


if __name__ == '__main__':
    unittest.main()
