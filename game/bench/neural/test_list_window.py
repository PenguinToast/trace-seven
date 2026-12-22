"""Windowed observation intervention, with open memory on actual histories."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from list_window import Window


class WindowHistory(unittest.TestCase):
    def test_title_only_with_turn_local_state_and_unmodified_return_state(self):
        clock = Window([dict(runner='net',corp='medium') for _ in range(4)],False)
        board = torch.zeros(4,4,32,dtype=torch.long)
        board[:,:,:2] = torch.tensor([[5,1],[6,2],[7,2],[6,8]])
        board[:,:,4] = torch.tensor([2,3,2,1])
        actions = torch.zeros(4,2,36,dtype=torch.long)
        actions[:,:,2] = 4
        def choose(turn,active=1,phase=2):
            state = torch.tensor([[1,active,turn,phase]]*4)
            clock.pending = list(range(4))
            hidden = torch.zeros(4,1)
            result = torch.full_like(hidden,9)
            outer = result,None,None,result
            out = clock.choose(self,(state,board,actions),dict(hidden=hidden),outer)
            self.assertIs(out[-1],result)
            self.assertTrue(torch.equal(board[:,1,0],torch.full((4,),6)))
            return out[0].flatten().tolist()
        self.assertEqual(choose(1,phase=1), [9]*4)
        self.assertEqual(choose(1), [9,1,9,1])
        self.assertEqual(choose(1), [9,2,9,2])
        self.assertEqual(choose(2,active=0), [9]*4)
        self.assertEqual(choose(2), [9,9,1,1])
        self.assertEqual(choose(3), [9]*4)

    def forward(self,state,board,actions,hidden):
        self.assertEqual(board[:,:,4].tolist(),[[2,3,2,1]]*4)
        self.assertEqual(board[:,:,1].tolist(),[[1,2,2,8]]*4)
        self.assertEqual(actions[:,:,2].tolist(),[[4,4]]*4)
        for i,ids in enumerate(board[:,:,0].tolist()):
            turn = int(state[i,2])
            self.assertEqual(ids, [5,0,0,6] if i in (turn,3) else [5,6,7,6])
        return hidden+1,None,None,hidden+1
