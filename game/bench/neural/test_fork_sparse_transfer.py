"""Paired counts use only pre-action evidence. Rotate registration indices together."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_sparse_transfer as f


def menus():
    sample = []
    for j,q in enumerate([.6,.95,.5,.8,.75,.625,.9]):
        p = np.array([q,1-q])
        x = np.zeros((2,192))
        x[0,j] = j+1
        x -= p@x
        y = np.zeros((5,2,3))
        y[:,0,1] = np.linspace(.2,.8,5)
        y[:,1,1] = .1+.06*j
        sample.append(f.study.Menu(p,x,0,1,1.,.4,y))
    return sample


class Transfer(unittest.TestCase):
    def test_only_selected_openings_differ_from_common_draw(self):
        rows = menus()
        weights = f.allocation(rows,np.random.default_rng(1482))
        single,full,mass,random,distance = weights
        self.assertEqual(single.shape,(5,f.DRAWS,7))
        self.assertTrue(np.all((single==0)|(single==1)))
        self.assertTrue(np.all(mass[..., [0,2,5]]==full[..., [0,2,5]]))
        for arm in mass,random,distance:
            self.assertTrue(np.all((arm==single)|(arm==full)))
            self.assertTrue(np.all((arm==full).sum(-1)==3))
        altered = [replace(m,values=1-m.values,before=1-m.before) for m in rows]
        np.testing.assert_array_equal(weights,f.allocation(altered,np.random.default_rng(1482)))

    def test_no_scoring_menu_enters_any_direction_or_scaling(self):
        rows = menus()
        fits,n = f.fit(rows,1,2)
        self.assertEqual(n,5)
        for j in (2,5):
            rows[j] = None
        np.testing.assert_array_equal(fits,f.fit(rows,1,2)[0])
        self.assertTrue((fits[:,[2,5]]==0).all())
        # A full step has no allocation noise, even when suffixes differ.
        steps = fits.reshape(len(f.ARMS),5,f.DRAWS,-1)[1]
        np.testing.assert_allclose(steps,np.repeat(steps[:,:1],f.DRAWS,axis=1))
        self.assertFalse(np.allclose(steps[0],steps[-1]))
        # Compute expected squared movement explicitly on just the five menus.
        squares = np.mean([((fits@m.x.T)**2)@m.p for m in rows if m is not None],axis=0)
        np.testing.assert_allclose(squares,f.study.RMS**2)
