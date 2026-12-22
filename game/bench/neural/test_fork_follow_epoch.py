"""Follow-through terms replace the played advantages, without changing the original tape."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from fork_follow_epoch import prepare
from fork_followthrough import split
from test_fork_followthrough import example


class ActorTerms(unittest.TestCase):
    def test_shared_root_unchanged_other_decisions_and_critic(self):
        data = example()
        seq,k,pair,end,_,frames,_ = data
        seq.advantages = np.arange(6,dtype=np.float32)
        seq.returns = seq.advantages.copy()
        other = object()
        branches = [(pair.mass,*split(*data))]
        for mode,expected,weight in [('opening',3.,0.),('live',.2,0.),('paired',.12,.4)]:
            local,selected,extras,changed = prepare(mode,[other,seq],[(seq,k,pair,.2)],branches)
            self.assertIs(other,local[0])
            self.assertIs(local[1].returns,seq.returns)
            self.assertIs(local[1].behavior,seq.behavior)
            self.assertIs(local[1],selected[0][0])
            self.assertEqual(selected[0][1:],(k,pair,.2))
            self.assertEqual(extras[0][1],weight)
            self.assertEqual(changed,[] if mode == 'opening' else [(0,3)])
            np.testing.assert_allclose(local[1].advantages,[0,1,2,expected,4,5])
            np.testing.assert_array_equal(seq.advantages,np.arange(6))

    def test_swapping_the_stratum_mass_is_rejected(self):
        data = example()
        seq,k,pair = data[:3]
        with self.assertRaisesRegex(ValueError,'Misaligned'):
            prepare('paired',[None,seq],[(seq,k,pair,.2)],[(1.-pair.mass,*split(*data))])
