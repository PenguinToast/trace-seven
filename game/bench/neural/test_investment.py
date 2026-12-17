"""The treatment may change only one hand play on an otherwise matched deal."""
from types import SimpleNamespace
import unittest

import numpy as np

from investment import FIELD, LANES, Pairs, investments, report, target, unpack


def menu(active=False):
    state = np.zeros(48, dtype='<i2')
    state[[0, 1, 2, 3, 13, 14]] = [1, 1, 2, 2, 5, 3]
    board = np.zeros((3, 32), dtype='<i2')
    board[:, :2] = [[3, 6], [3, 6], [3, 13 if active else 2]]
    actions = np.zeros((4, 36), dtype='<i2')
    actions[:, :3] = [[0, 1, 0], [3, 4, 1], [3, 4, 2], [3, 8, 3]]
    return np.array([3, 4, -1, 0, *state, *board.flat, *actions.flat, -1, -1, -1], dtype='<i2')


def driver():
    raw = SimpleNamespace(remaining=[2])
    raw.send = lambda w, reply: setattr(raw, 'reply', reply)
    return Pairs(raw, [dict(index=0, corp='past', runner='net')]*2, 'test-dev', {3: 'conduit'})


def step(d, a, b, sampled=(0, 0)):
    d.pending[0] = [dict(i=i, side='runner', row=x.tobytes()) for i, x in enumerate([a, b])]
    d.send(0, sampled)
    return d.driver.reply


class InvestmentTest(unittest.TestCase):
    def test_click_in_activation_cost_not_effect_or_an_event(self):
        base = dict(side='runner', type='resource', text='Once per turn → [click]: Gain 2[credit].')
        catalog = dict(income=base, refund=dict(base, text='[trash]: Gain [click].'),
                       run=dict(base, type='event'), corp=dict(base, side='corp'),
                       draw=dict(base, text='On install, load 2.\n[click], hosted power counter: Draw.'))
        self.assertEqual(investments(list(catalog), catalog), {1: 'income', 5: 'draw'})

    def test_real_hand_copies_only_and_no_installed_or_hosted_duplicate(self):
        s, b, a = unpack(menu())
        pick = lambda: target(s, b, a, {3: 'example'}, 'seed')
        self.assertEqual(pick()['legal'], [1, 2])
        a[2, 2] = 3  # points to the registered deck, not the grip
        self.assertEqual(pick()['legal'], [1])
        b[2, 1] = 13
        self.assertIsNone(pick())
        b[2, [1, 26]] = [17, 1]
        self.assertIsNone(pick())
        b[2, 26] = -1  # held on a card, not installed
        self.assertEqual(pick()['install'], 1)
        s[24] = 2
        self.assertIsNone(pick())

    def test_only_install_is_forced_then_usage_tracks_real_actions(self):
        d = driver()
        reply = step(d, menu(), menu())
        self.assertEqual(reply[0], 0)
        self.assertIn(reply[1], [1, 2])
        self.assertEqual(step(d, menu(), menu(True)), [0, 0])
        self.assertEqual(step(d, menu(), menu(True), (0, 3)), [0, 3])
        self.assertEqual(d.counts[1], dict(seen=1, menus=2, uses=1))
        self.assertEqual(d.counts[0]['uses'], 0)

    def test_pre_switch_bytes_and_draws_must_match_even_after_natural_install(self):
        with self.assertRaisesRegex(ValueError, 'observation or draw'):
            step(driver(), menu(), menu(True))
        with self.assertRaisesRegex(ValueError, 'observation or draw'):
            step(driver(), menu(), menu(), (1, 2))
        d = driver()
        self.assertEqual(step(d, menu(), menu(), (2, 2)), [2, 2])
        self.assertFalse(d.events[0]['changed'])
        with self.assertRaisesRegex(ValueError, 'observation or draw'):
            step(d, menu(True), menu(True), (0, 3))

    def test_include_losses_and_noops_with_hard_separate(self):
        won = dict(winner='runner', step_cap=None, seen=0, menus=0, uses=0)
        lost = dict(won, winner='corp')
        event = dict(name='conduit', changed=True)
        rows = [dict(index=i, lane=l, opponent=o, event=event if i else None,
                     corp='id-a', runner='id-b', lists=['a'*16, 'b'*16],
                     schedule=['dev-corp-1-a', 'dev-runner-1-a'],
                     baseline=lost if o == 'hard' else won, install=won if i == (o == 'hard') else lost)
                for l in LANES for o in FIELD for i in (0, 1)]
        a = report(rows, 2)['scratch']
        self.assertEqual(a['transfer']['games'], 6)
        self.assertEqual(a['transfer']['difference']['lost'], 3)
        self.assertEqual(a['hard']['difference']['gained'], 1)
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            report(rows[:-1], 2)
