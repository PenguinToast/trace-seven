import base64
from copy import deepcopy
import random
import unittest
from unittest.mock import Mock

import numpy as np

from event_probe import FIELD, LIMIT, Pairs, follow, proposal, report


PRINTS = {5: 'jailbreak', 9: 'chastushka'}


def request(i=0, step=7, *, choice=False, held=False):
    board = np.zeros((3, 32), dtype='<i2')
    board[:, :2] = [[5, 6], [5, 6], [9, 6]]
    if held:
        board[1, 1], board[1, 26] = 17, -1
    state = np.zeros(48, dtype='<i2')
    state[:4] = [1, 1, 3, 3 if choice else 2]
    state[13:15] = [5, 3]
    if choice:
        options = [dict(kind='choice', pickPurpose='run', mode=s, warning=False) for s in ('hq', 'rd')]
        actions = np.zeros((2, 36), dtype='<i2')
        actions[:, 1] = 44
        actions[:, 4] = [1, 2]
        menu = dict(turn=3, phase='choice', step=step, focus='jailbreak', actions=options)
    else:
        options = [dict(kind='run', server='rd', warning=False),
                   *(dict(kind='play', id='jailbreak', runTargets=['hq', 'rd'], warning=False) for _ in range(2)),
                   dict(kind='play', id='chastushka', runTargets=['hq'], warning=False)]
        actions = np.zeros((4, 36), dtype='<i2')
        actions[0, 1], actions[0, 4] = 3, 2
        actions[1:, :3] = [[5, 4, 1], [5, 4, 2], [9, 4, 3]]
        menu = dict(turn=3, phase='action', step=step, actions=options)
    row = np.concatenate(([3, len(actions), -1, 0], state, board.ravel(), actions.ravel(), [-1]*3)).astype('<i2')
    return dict(side='runner', pilot='net', i=i, row=base64.b64encode(row).decode('ascii'), eventMenu=menu)


def twins():
    return Pairs(Mock(remaining=[2]), [dict(index=0, runner='net', corp='medium')]*2, 'open', PRINTS)


def game(i):
    run = dict(kind='basic', server='rd', finalServer='hq', before=dict(step=7), stolenPoints=2, accesses=2)
    if i:
        run.update(kind='event', source='jailbreak')
    return dict(i=i, corp='corpID', runner='runnerID', lists=['a'*16, 'b'*16],
                schedule=['dev-corp-1-a', 'dev-runner-1-a'], steps=111, reason='points',
                winner='runner', runAudit=dict(runs=[run]))


class EventProbeTest(unittest.TestCase):
    def test_only_legal_matching_physical_events_on_sampled_central_run(self):
        item = request(held=True)
        state = random.getstate()
        events = [proposal(item, 0, PRINTS, i) for i in range(20)]
        self.assertEqual(state, random.getstate())
        self.assertEqual({e['play'] for e in events}, {1, 2})
        self.assertEqual(events[0]['alternatives'], ['jailbreak']*2)
        self.assertIsNone(proposal(item, 1, PRINTS, 1))
        with self.assertRaisesRegex(ValueError, 'aligned'):
            proposal(item, 0, {5: 'overclock'}, 1)
        options = item['eventMenu']['actions']
        options[1]['warning'] = True
        options[2]['runTargets'] = []
        self.assertIsNone(proposal(item, 0, PRINTS, 1))
        options[0]['server'] = 'archives'
        self.assertIsNone(proposal(item, 0, PRINTS, 1))
        options[0]['server'] = 'hq'
        with self.assertRaisesRegex(ValueError, 'Misaligned'):
            proposal(item, 0, PRINTS, 1)

    def test_reverse_worker_order_payment_then_only_own_target_once(self):
        p = twins()
        p.pending[0] = [request(1), request()]
        p.send(0, [0, 0])
        event = p.events[0]
        p.driver.send.assert_called_with(0, [event['play'], 0])
        self.assertEqual(len(event['prefix']), 64)
        payment = request(1, 8, choice=True)
        payment['eventMenu']['actions'] = [dict(kind='funding')]*2
        p.pending[0] = [payment]
        p.send(0, [0])
        p.driver.send.assert_called_with(0, [0])
        self.assertEqual(event['follow'], 'pending')
        p.pending[0] = [request(1, 9, choice=True)]
        p.send(0, [0])
        p.driver.send.assert_called_with(0, [1])
        self.assertEqual(event['follow'], 'forced')
        self.assertEqual(event['prompt'], 9)
        self.assertEqual(follow(event, request(1, 10, choice=True), 0), 0)

    def test_other_focus_ambiguous_or_late_prompt_cannot_arm_a_later_run(self):
        for change in ('focus', 'target', 'warning', 'turn', 'run'):
            with self.subTest(change=change):
                event = proposal(request(), 0, PRINTS, 1)
                item = request(1, 9, choice=True)
                menu = item['eventMenu']
                if change == 'target':
                    menu['actions'][0]['mode'] = 'rd'
                elif change == 'warning':
                    menu['actions'][1]['warning'] = True
                else:
                    menu[change] = dict(focus='overclock', turn=4, run='hq')[change]
                self.assertEqual(follow(event, item, 0), 0)
                self.assertNotEqual(event['follow'], 'pending')
                self.assertEqual(follow(event, request(1, 10, choice=True), 0), 0)

    def test_different_prefix_or_unchanged_outcome_rejected(self):
        p = twins()
        for batch, draws in [([request()], [0]), ([request(), request(1)], [1, 0]),
                             ([request(), request(1, step=8)], [0, 0]),
                             ([request(), request(1, held=True)], [0, 0])]:
            p.pending[0] = batch
            with self.assertRaisesRegex(ValueError, 'Divergent'):
                p.send(0, draws)
        p.driver.send.assert_not_called()
        with self.assertRaisesRegex(ValueError, 'Unchanged twins'):
            list(p.results([game(0), game(1)], 'medium'))

    def test_auto_launch_redirect_caps_fallback_and_intention_to_treat(self):
        p = twins()
        p.events[0] = proposal(request(), 0, PRINTS, 1)
        games = [game(0), game(1)]
        first, = p.results(games, 'medium')
        self.assertEqual(first['event']['follow'], 'no-menu')
        self.assertTrue(first['swap']['same_target'])
        self.assertEqual(first['swap']['ledger'], games[1]['runAudit']['runs'])
        self.assertEqual(first['swap']['launch']['finalServer'], 'hq')
        del games[1]['winner'], games[1]['reason']
        games[1].update(steps=LIMIT, step_cap=LIMIT, turns=55, runAudit=dict(runs=[]))
        capped, = p.results(games, 'guarded')
        unchanged, = twins().results([game(0), dict(game(0), i=1)], 'past')
        rows = [first, capped, unchanged, dict(first, opponent='hard')]
        summary = report(rows, 1)
        self.assertTrue(summary['blocked_by_caps'])
        self.assertEqual(summary['groups']['medium_guarded']['fallback'], 1)
        self.assertEqual(summary['groups']['transfer']['eligible'], 2)
        self.assertEqual(summary['groups']['transfer']['difference']['pp'], -33.33)
        self.assertEqual(summary['groups']['hard']['difference']['pp'], 0)
        self.assertEqual(summary['groups']['medium_guarded']['swap']['caps'], 1)
        for invalid in (rows[:-1], rows + [first], deepcopy(rows)):
            if len(invalid) == len(FIELD):
                invalid[-1]['lists'][0] = 'c'*16
            with self.assertRaises(ValueError):
                report(invalid, 1)
