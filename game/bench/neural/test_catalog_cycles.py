"""The offline stall signal must remain private to a game and seat."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from catalog_cycles import Diagnostic, shape


def example(i, seat=0, voluntary=True):
    n, m = 3, 2 if voluntary else 1
    x = np.zeros(52+33*n+36*m, np.int16)
    x[:2] = n,m
    x[4] = seat
    b = x[52:52+32*n].reshape(n,32)
    b[:,:3] = [[3,10,4],[7,10,2],[i,22,0]]
    a = x[52+32*n:-n].reshape(m,36)
    a[:,0] = [3,7][:m]
    if i%2:
        b[:2] = b[1::-1].copy()
        a[:] = a[::-1].copy()
    x[2:4] = 0,i
    x[-n:] = i
    return x


class Stall(unittest.TestCase):
    def test_equivalent_menus_and_changed_clock_or_multiplicity(self):
        a = example(0)
        b = example(1)
        self.assertEqual(shape(a),shape(b))
        for index in (6, 10, 52, 52+3*32, 53+3*32):
            other = b.copy()
            other[index] += 1
            self.assertNotEqual(shape(a),shape(other))

    def test_widen_only_after_local_threshold_keep_earlier_exact_widening(self):
        clock = Diagnostic(True)
        observe = clock.observe
        seat = (0,'corp')
        self.assertFalse(any(observe(seat,example(i)) for i in range(15)))
        self.assertFalse(observe((1,'corp'),example(15)))
        self.assertFalse(observe((0,'runner'),example(15,1)))
        self.assertTrue(observe(seat,example(15)))
        self.assertFalse(any(observe(seat,example(i,voluntary=False)) for i in range(32)))
        for live in (False,True):
            original = Diagnostic(live)
            self.assertEqual([original.observe(seat,example(0)) for _ in range(4)], [False]*3+[True])
        shadow = Diagnostic(False)
        self.assertFalse(any(shadow.observe(seat,example(i)) for i in range(16)))
        self.assertEqual(shadow.extra,[15])
