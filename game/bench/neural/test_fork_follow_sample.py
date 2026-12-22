"""Resample the matchup, including every absent and extreme opening."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from fork_follow_sample import INDEX, N, summarize


class FollowSample(unittest.TestCase):
    def test_pooled_second_moments_keep_matchups_together(self):
        self.assertEqual(len(set(INDEX)),N)
        self.assertTrue(min(INDEX)>=12 and max(INDEX)<430)
        x = np.zeros((4,N,3))
        # Anticorrelated scores inside each registration. The resampled
        # paired estimate is constant only when learners stay together.
        x[0,::2] = [2,0,2]
        x[1,1::2] = [2,0,2]
        x[2] = [4,4,0]
        x[3] = [4,4,0]
        r = summarize(x)
        self.assertEqual(r['by_policy'],[100,100,0,0])
        self.assertEqual(r['percent'],20)
        self.assertEqual(r['paired95'],[20,20])
        self.assertEqual(r['omit_one'],[20,20])
        self.assertAlmostEqual(r['largest_pair_share'],1/N)
        x[2,0] = [4,5,0]
        with self.assertRaisesRegex(ValueError,'Invalid second moments'):
            summarize(x)
