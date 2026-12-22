"""Fair target masks and complete held-registration scoring."""
from pathlib import Path
import sys
import unittest
import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from turn_menu_future import ARMS, N, windows, labels, summarize


class Forecasts(unittest.TestCase):
    def test_targets_never_skip_rounds_or_leak_across_games_and_folds(self):
        game = np.repeat([0,1,2,N,N+1,N+2],7)
        turn = np.tile([1,1,1,2,2,4,4],6)
        fit = np.flatnonzero(game%N!=0)
        i,same,nxt,control = windows(game,turn,fit,99)
        self.assertEqual(i.tolist(),[7,8,14,15,28,29,35,36])
        self.assertEqual(same.tolist(),(i+1).tolist())
        self.assertEqual(nxt.tolist(),[10,10,17,17,31,31,38,38])
        self.assertTrue((game[nxt]!=game[control]).all())
        self.assertTrue((game[nxt]//N==game[control]//N).all())
        self.assertTrue(np.array_equal(np.sort(nxt),np.sort(control)))
        with self.assertRaisesRegex(ValueError,'Split'):
            windows(game,turn,fit[1:],99)
        data = dict(game=game,turn=turn,mean=torch.arange(42.).square()[:,None])
        pos,table = labels(data,fit,99)
        self.assertTrue(np.array_equal(fit[pos.numpy()],i))
        for y in table.values():
            self.assertAlmostEqual(y.square().mean().item(),1.,places=5)

    def test_missing_openings_contribute_zero_and_all_continuations_stay_paired(self):
        ids = np.arange(1675)
        wins = np.ones((5,len(ids)))
        pred = {a:np.zeros((3,len(ids))) for a in ARMS}
        pred['next'][:,0] = -1.
        wins[0,0] = -1.
        result = summarize(ids,wins,pred)
        diff = result['contrasts']['next-value']
        self.assertEqual(diff['switches'],1)
        self.assertAlmostEqual(diff['pp'],-60./(4*N))
        self.assertGreaterEqual(diff['joint_95'][1],0.)
        with self.assertRaisesRegex(ValueError,'paired data'):
            summarize(ids,wins[:-1],pred)
