"""The only changed sample must be the eligible decision on its original stream."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from turn_finish import Complete, score, summarize


class Completion(unittest.TestCase):
    def test_prefix_and_release(self):
        actor = Complete([[1,0],[0,1]],[dict(index=1,turn=4,actions=[1,2]),None])
        menus = np.zeros((2,52),dtype=np.int16)
        menus[:,1] = 3
        menus[:,[4,5,6,7,18]] = [1,1,4,2,2]
        actors = [(0,'runner'),(1,'runner')]
        scores = np.log(np.array([[.5,.2,.3],[.5,.3,.2]]))
        self.assertEqual(actor.choose(actors,menus,scores,[2,0]),[1,0])
        self.assertEqual(actor.choose(actors,menus,scores,[0,1]),[2,1])
        self.assertEqual(actor.choose(actors[:1],menus[:1],scores[:1],[1]),[1])
        self.assertAlmostEqual(actor.interventions[0]['mass'],.5)
        self.assertEqual(actor.drift,[1,0])
        self.assertIsNone(actor.interventions[1])

    def test_already_used_and_wrong_seat(self):
        at = dict(index=0,turn=4,actions=[1])
        scores = np.log(np.array([[.9,.1]]))
        row = np.zeros(52,dtype=np.int16)
        actor = Complete([[1]],[at])
        self.assertEqual(actor.choose([(0,'runner')],[row],scores,[0]),[1])
        self.assertIsNone(actor.interventions[0])
        with self.assertRaises(ValueError):
            Complete([[0]],[at]).choose([(0,'corp')],[row],scores,[0])

    def test_pairs_without_events_stay_in_paired_mean(self):
        offers = [dict(index=1,actions=[1])]+[None]*101
        control = dict(choices=[[0,0] for i in range(102)],
                       ends=[dict(deal=i,winner='corp') for i in range(102)])
        out = dict(choices=[[0,1]]+control['choices'][1:],drift=[0]*102,
                   ends=[dict(deal=0,winner='runner')]+control['ends'][1:],
                   interventions=[dict(index=1,original=0,selected=1,mass=.1)]+[None]*101)
        rows = score(control,offers,out)
        self.assertAlmostEqual(summarize([rows]*3)['delta_pp'],100/102)
        out['choices'][0][0] = 1
        with self.assertRaises(ValueError):
            score(control,offers,out)
        out['choices'][0][0] = 0
        out['choices'][1] = [1,1]
        with self.assertRaises(ValueError):
            score(control,offers,out)


if __name__ == '__main__':
    unittest.main()
