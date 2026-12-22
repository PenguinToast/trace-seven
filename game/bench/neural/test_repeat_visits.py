import unittest
from types import SimpleNamespace

import numpy as np
import torch

from repeat_visits import Visits, key, widen


def row(seat=0):
    raw = np.zeros(52+33+2*36,dtype=np.int16)
    raw[:5] = [1,2,-1,0,seat]
    raw[-1] = -1
    return raw


class RepeatedPositions(unittest.TestCase):
    def test_only_observations_count_and_seat_history_stays_local(self):
        x = row()
        actor = Visits()
        self.assertEqual([actor.observe((0,'corp'),x) for _ in range(4)], [False]*3+[True])
        self.assertFalse(actor.observe((1,'corp'),x))
        self.assertFalse(actor.observe((0,'runner'),row(1)))
        after = x.copy()
        after[[2,3,-1]] = [1,-1,1]
        self.assertEqual(key(x),key(after))
        for j in (6,52,84,120):
            alt = x.copy()
            alt[j] += 1
            self.assertFalse(actor.observe((0,'corp'),alt))
        with self.assertRaises(ValueError):
            actor.observe((0,'corp'),row(1))

    def test_no_illegal_mass_or_gradient_on_padding(self):
        x = torch.tensor([[2.,-5.,-torch.inf],[1.,-1.,-torch.inf]],requires_grad=True)
        y = widen(x,[True,False])
        self.assertTrue(torch.equal(y[1],x[1]))
        expected = .75*x[0,:2].softmax(0)+.25/2
        torch.testing.assert_close(y[0].softmax(0)[:2],expected)
        self.assertTrue(y[:,2].isneginf().all())
        y[0].log_softmax(0)[1].backward()
        self.assertTrue(torch.isfinite(x.grad).all())
        self.assertEqual(float(x.grad[0,2]),0.)
        self.assertGreater(float(x.grad[0,1]),0.)
        with self.assertRaises(ValueError):
            widen(torch.tensor([[1.,-torch.inf]]),[True])

    def test_visit_indices_survive_shuffle_and_terminal_sign(self):
        actor = Visits()
        seqs = [SimpleNamespace(rows=[row(k) for _ in range(5)]) for k in (0,1)]
        for k, seq in enumerate(seqs):
            for x in seq.rows:
                actor.observe((0,('corp','runner')[k]),x)
                x[2] = 1
            seq.rows[-1][3] = 1
        apply = actor.prepare(seqs)
        x = torch.tensor([[1.,-4.]]*8)
        y = apply(x,[(seqs[1],4),(seqs[0],0)],4)
        self.assertTrue(torch.equal(y,widen(x,[True]+[False]*6+[True])))
        with self.assertRaises(ValueError):
            actor.prepare(seqs)

    def test_changed_menu_rejected_before_training(self):
        actor = Visits()
        seqs = [SimpleNamespace(rows=[row(i)]) for i in (0,1)]
        for i,s in enumerate(('corp','runner')):
            actor.observe((0,s),seqs[i].rows[0])
        seqs[1].rows[0][90] = 4
        with self.assertRaises(ValueError):
            actor.prepare(seqs)


if __name__ == '__main__':
    unittest.main()
