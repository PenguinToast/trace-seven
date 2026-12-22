"""The future-action coupling may alter correlation, never the intended marginal."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_race as f


def row(ids=(13, 5, 17), turn=2, phase=2, offset=0):
    m = np.zeros(52+33+36*len(ids), dtype='<i2')
    m[:4] = 1, len(ids), -1, 0
    m[-1] = -1
    m[4:8] = 1, 1, turn, phase
    a = m[84:-1].reshape(len(ids),36)
    a[:,0] = ids
    a[:,1] = 5
    a[:,2] = offset
    return dict(row=m.tobytes())


class Race(unittest.TestCase):
    def test_prompt_and_previous_turn_dont_shift_the_next_clock(self):
        p = np.array([.1, .2, .7])
        a, b = f.Race('a'), f.Race('a')
        b.choose(row(phase=3), p)
        for _ in range(60):
            self.assertEqual(a.choose(row(), p), b.choose(row(), p))
        b.choose(row(), p)
        for _ in range(60):
            self.assertEqual(a.choose(row(turn=3), p), b.choose(row(turn=3), p))
        self.assertEqual(sum(a.visits.values()), 120)

    def test_semantic_reorder_and_overlapping_submenu(self):
        p = np.log([.2,.35,.45])
        a, b, c = (f.Race('order') for _ in range(3))
        picks = set()
        for _ in range(100):
            i = a.choose(row(), p)
            picks.add(i)
            j = b.choose(row((17, 13, 5), offset=1), p[[2,0,1]])
            self.assertEqual(i, (2,0,1)[j])
            sub = c.choose(row((13, 17)), p[[0,2]])
            if i != 1:
                self.assertEqual(i, 2*sub)
        self.assertEqual(picks, set(range(3)))

    def test_duplicate_moves_keep_their_own_softmax_mass(self):
        sampler = f.Race('calibration')
        p = np.array([.08,.17,.50,.25])
        frame = row((5,5,5,17))
        totals = np.bincount([sampler.choose(frame, np.log(p)) for _ in range(16000)])
        np.testing.assert_allclose(totals/16000, p, atol=.012, rtol=0.)

    def test_reject_bad_frame_without_advancing_clock(self):
        s = f.Race('bad')
        hidden = bytearray(row()['row'])
        hidden[-2:] = b'\0\0'
        for item, scores in [(dict(row=hidden),[1,1,1]), (row(),[1,1]), (row(),[np.nan,1,2])]:
            with self.assertRaises(ValueError):
                s.choose(item,scores)
        self.assertFalse(s.visits)


if __name__ == '__main__':
    unittest.main()
