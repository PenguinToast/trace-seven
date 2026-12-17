from types import SimpleNamespace
import random
import unittest

import numpy as np

from deviation import Twins, intervention, contrast


def menu(actions, encounter=False):
    state = np.zeros(48, dtype='<i2')
    state[[0, 1, 3, 24]] = [1, 1, 10 if encounter else 2, 10 if encounter else 0]
    board = np.zeros((3, 32), dtype='<i2')
    board[0,[1,5,7,13]] = [14, 1, 2, 1]
    board[1,[0,1,13,14,16,21]] = [9,15,2,1,1,1]
    board[2,[0,1]] = [7,6]
    moves = np.zeros((len(actions),36),dtype='<i2')
    for row, a in zip(moves,actions):
        for k,x in a.items():
            row[k] = x
    return np.asarray([3,len(actions),-1,0,*state,*board.flat,*moves.flat,-1,-1,-1],dtype='<i2')


def proposal(row, choice, kind='install'):
    return intervention(row,choice,kind,{7},random.Random(11))


class PairedRunnerTests(unittest.TestCase):
    def setUp(self):
        self.row = menu([{1:3,3:1}, {0:7,1:4,2:3}, {1:1}])

    def test_setup_requires_a_legal_play_from_grip_against_a_guarded_advanced_remote(self):
        self.assertEqual(proposal(self.row,1)['alternate'],0)
        self.assertFalse(proposal(self.row,0)['forward'])
        self.assertIsNone(proposal(self.row,2))
        self.assertTrue(proposal(self.row,2,'commit')['forward'])
        for k in (5,7,13):
            invalid = self.row.copy()
            invalid[52+k] = 0
            self.assertIsNone(proposal(invalid,1))
        self.row[52+2*32+1] = 7
        self.assertIsNone(proposal(self.row,0))
        self.row[-1] = 5
        self.assertRaises(ValueError,proposal,self.row,0)

    def test_break_must_cover_an_end_or_all_live_subroutines(self):
        row = menu([{1:12}, {1:10,3:2,8:1}],True)
        self.assertIsNone(proposal(row,0,'break'))
        row[52+3*32+36+21] = 1
        self.assertEqual(proposal(row,0,'break')['alternate'],1)
        row[52+32+14] = 0
        self.assertIsNone(proposal(row,0,'break'))

    def test_change_exactly_one_move_and_validate_prefix_checks_on_both_seats(self):
        sent = []
        env = SimpleNamespace(remaining=[2],send=lambda w,answers:sent.append(answers))
        twins = Twins(env,[dict(index=9)]*2,'test','install',{7})
        items = [dict(i=i,side='runner',row=self.row.tobytes()) for i in [1,0]]
        for _ in range(2):
            twins.pending[0] = items
            twins.send(0,[1,1])
        self.assertEqual(sent,[[0,1],[1,1]])
        twins = Twins(env,[dict(index=9)]*2,'test','install',{7})
        twins.pending[0] = [dict(item,side='corp') for item in items]
        self.assertRaises(ValueError,twins.send,0,[0,1])

    def test_out_of_sample_rule_counts_ties_and_unchanged_deals(self):
        hit = dict(event=dict(forward=True,x=[1]+[0]*20), original=False, altered=True)
        miss = dict(hit,original=True,altered=False)
        none = dict(event=None,original=True,altered=True)
        result = contrast([hit]*40 + [miss]*10 + [none]*30)
        self.assertEqual((result['switched'],result['pp']), (10,-25))
