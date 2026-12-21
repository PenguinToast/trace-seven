import base64
from copy import deepcopy
import unittest

import numpy as np

from catalog_batch import SIDES, authorize, frame, lists


class CoverageTest(unittest.TestCase):
    def test_registration_and_first_identity_must_match_on_both_sides(self):
        pair = {s:dict(identity=s, cards={s+'-card':j}) for j,s in enumerate(SIDES,1)}
        ids = {'corp':3, 'runner':4, 'corp-card':1, 'runner-card':2}
        expected = (lists(pair, ids), pair)
        for seat, s in enumerate(SIDES):
            row = np.zeros(52+33*4+36,dtype='<i2')
            row[:5] = [4,1,-1,0,seat]
            board = row[52:52+32*4].reshape(4,32)
            board[:,0] = board[:,1] = np.arange(1,5)
            board[:,4] = [1,2,1,1]
            row[52+32*4+1] = 1
            row[-4:] = -1
            def packet():
                return dict(side=s,row=base64.b64encode(row).decode())
            np.testing.assert_equal(frame(packet(),expected,ids,True),row)
            board[2+1-seat,0] = 1
            with self.assertRaisesRegex(ValueError, 'identity'):
                frame(packet(),expected,ids,True)
            board[1-seat,4] += 1
            with self.assertRaisesRegex(ValueError, 'list'):
                frame(packet(),expected,ids,False)

    def test_audit_before_any_reward_labels(self):
        expected = [dict(deal=i, steps=4, passes=2, winner=side, digest=str(i))
                    for i, side in enumerate(SIDES)]
        streams = {(i,s):[(np.zeros(4,dtype=np.int16),)] for i in range(2) for s in SIDES}
        choices = [[0,0],[1,1]]
        audit = dict(checked=deepcopy(expected))
        audit['checked'][1]['digest'] = 'wrong'
        with self.assertRaisesRegex(ValueError,'Unverified'):
            authorize(expected,audit,choices,streams)
        audit = dict(checked=deepcopy(expected))
        with self.assertRaisesRegex(ValueError,'Incomplete'):
            authorize(expected,audit,[choices[0],[]],streams)
        self.assertTrue(all(rows[-1][0][3] == 0 for rows in streams.values()))
        trainees = authorize(expected,audit,choices,streams)
        self.assertEqual([rows[-1][0][3] for rows in trainees],[1,-1,-1,1])
        with self.assertRaisesRegex(ValueError,'labeled'):
            authorize(expected,audit,choices,streams)
