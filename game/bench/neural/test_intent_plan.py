import unittest
from copy import deepcopy

import numpy as np

import intent_key as key
import intent_plan as p


def face(card, zone, server=0, host=0):
    row = np.zeros(32, dtype=np.int32)
    row[0], row[1], row[2], row[20] = card, zone, server, host
    return row


def move(card=0, kind=1, src=0, tgt=0, site=0):
    action = np.zeros(36, dtype=np.int32)
    action[:5] = card, kind, src, tgt, site
    return action


class Intent(unittest.TestCase):
    def test_permuting_board_and_menu_preserves_visible_action(self):
        a, b = face(31, 6), face(9, 13)
        original = key.menu(np.array([a, b]), np.array([move(31, 4, 1), move()]))
        shuffled = key.menu(np.array([b, a]), np.array([move(), move(31, 4, 2)]))
        self.assertTrue(all(original))
        self.assertEqual(original, shuffled[::-1])
        self.assertNotEqual(original[0], key.menu(np.array([a, b]), np.array([move(31, 4, 2)]))[0])

    def test_duplicate_copy_mode_and_unknown_action(self):
        a = face(31, 6)
        acts = np.array([move(31, 4, 1), move(), move(), move(31, 127)])
        self.assertEqual(key.menu(np.array([a, a]), acts), [None]*4)
        acts[2, 22] = 3
        self.assertTrue(all(key.menu(np.array([a]), acts)[:3]))

    def test_remote_identity_survives_renumbering_but_refuses_ambiguous_targets(self):
        def token(n, other=False, advanced=False):
            board = [face(0, 14, n), face(0, 16, n)]
            board[1][7] = int(advanced)
            if other:
                board.extend([face(0, 14, n+1), face(0, 16, n+1)])
            return key.menu(np.array(board), np.array([move(kind=3, tgt=1, site=n)]))[0]
        self.assertTrue(token(4))
        self.assertEqual(token(4), token(5))
        self.assertIsNone(token(4, True))
        self.assertNotEqual(token(4), token(4, advanced=True))

    def test_central_target_and_host_are_part_of_the_move(self):
        server = face(0, 14, 1)
        server[10] = 1
        rig = face(1, 13)
        child = face(10, 17, host=2)
        a = np.array([move(10, 8, 3, 1)])
        def intent():
            return key.menu(np.array([server, rig, child]), a)[0]
        initial = intent()
        self.assertTrue(initial)
        server[10:12] = [0, 1]
        self.assertNotEqual(intent(), initial)
        server[10:12] = [1, 0]
        rig[0] = 9
        self.assertNotEqual(intent(), initial)
        child[20] = 3
        self.assertIsNone(intent())

    def test_rank_only_acts_when_named_would_change_play(self):
        arms = ('release', 'rank', 'named')
        def choices(keys, name):
            return [key.apply(keys, name, 0, 1, arm)[0] for arm in arms]
        self.assertEqual(choices(['a', 'b', 'c'], 'c'), [0, 1, 2])
        self.assertEqual(choices(['a', 'b', 'c'], 'b'), [0, 1, 1])
        for target in ['x', 'a', 'b', None]:
            self.assertEqual(choices(['a', 'b', 'b'], target), [0, 0, 0])


class Plan(unittest.TestCase):
    def test_slot_does_not_shift_through_reactions_or_a_skipped_round(self):
        frame = dict(side='runner', main=True, turn=3, count=2)
        self.assertEqual(p.slot(3, frame, 2), 3)
        self.assertIsNone(p.slot(3, frame, 3))
        frame['turn'] = 4
        self.assertEqual(p.slot(3, frame, 0), 4)
        self.assertEqual(p.slot(3, frame, 3), 7)
        for change in (dict(side='corp'), dict(count=1), dict(main=False), dict(turn=5)):
            self.assertIsNone(p.slot(3, {**frame, **change}, 0))

    def test_rank_uses_held_out_scenarios_and_ties_keep_the_ordinary_line(self):
        values = np.zeros((2, 8, 4))
        names = [['x']*7, ['y']*7]
        values[1, :, 0] = 1.
        self.assertEqual(p.select(values, names)['future_named'], [0, 0, None])
        values[1, 1, 1:] = .5
        values[0, 5, 2] = .2
        named = p.select(values, names)
        self.assertEqual(named['opening'], [0, 0, None])
        self.assertEqual(named['future_named'], [0, 5, 'x'])
        for arm in ('current_release', 'current_named', 'current_rank'):
            self.assertEqual(named[arm], [1, 1, 'y'])
        values[:, :, 0] = -1.
        self.assertEqual(p.select(values, names), named)

    def test_cannot_mix_different_prefixes_or_move_on_a_miss(self):
        values = np.zeros((2, 8, 4))
        values[0, 6, 2] = 1.
        names = [['x']*7, ['y']*7]
        row = dict(root={}, table=values, names=names, choices=p.select(values, names))
        event = dict(prefix='abc', taken=0, ordinary=0, ranked=1, status='absent')
        games = [dict(root={}, trace='xyz', kind='terminal', winner='corp', steps=3,
                      event=deepcopy(event) if a.startswith('future') else None) for a in p.ARMS]
        p.join([row], games)
        for k, v in [('prefix', 'other'), ('taken', 1)]:
            broken = deepcopy(games)
            broken[-1]['event'][k] = v
            with self.assertRaises(ValueError):
                p.join([row], broken)


if __name__ == '__main__':
    unittest.main()
