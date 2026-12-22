from types import SimpleNamespace
import unittest

import numpy as np
import torch

from fork_surrogate import Fork, surrogate
import fork_update
import learning
import setup_credit as setup


def history(turns, outcome=1):
    rows, behavior = [], []
    for i, turn in enumerate(turns):
        row = np.zeros(52, np.int16)
        row[:3] = 1, 2, i % 2
        row[4:9] = 1, 1, turn, 2, 0
        row[18] = 1
        rows.append(row)
        behavior.append((-.5, min(i/16, .875), None))
    seq = learning.Sequence(rows, outcome, behavior)
    learning.credit(seq, .8, .95)
    return seq


def pair(seq, i, q=.75, extra=-1.):
    a = int(seq.rows[i][2])
    return seq, i, Fork(a, 1-a, q, (-.5, -1.25)), extra


class SetupCredit(unittest.TestCase):
    def test_exact_previous_turn_excludes_responses_and_singletons(self):
        s = history([1, 2, 2, 2, 2, 3, 4, 5])
        s.rows[2][1] = 1
        s.rows[3][5] = 0
        fork = pair(s, 5, .25)
        data, (record,) = setup.stage([s], [fork], [(s, 3)])
        self.assertTrue(record.paired)
        self.assertFalse(record.terminal)
        self.assertEqual(record.positions, (1, 4))
        self.assertEqual(data.rows[1].tolist(), [.25, 1., 1., -.5, -.5, 6/16, -17/16])
        self.assertTrue(torch.equal(setup.treatment(data, 'root').rows, fork_update.stage([s], [fork]).rows))

    def test_no_survivor_filter_no_delayed_credit_and_no_later_round_leak(self):
        a = history([1, 2, 2], -1)
        b = history([2, 4, 5, 6])
        c = history([1, 3])
        data, (x, y, z) = setup.stage([a, b, c], [pair(b, 1)], [(a, 3), (b, 3), (c, 3)])
        self.assertTrue(x.terminal)
        self.assertEqual(x.positions, (1, 2))
        self.assertFalse(x.paired or y.paired)
        self.assertEqual(z.positions, ())
        self.assertEqual(data.rows[1, 5:].tolist(), [-17/16]*2)
        self.assertEqual(data.rows[3, 5:].tolist(), [2/16]*2)
        self.assertEqual(data.rows[4, 5:].tolist(), [2/16, -17/16])
        self.assertTrue(torch.equal(setup.treatment(data, 'live').rows, data.rows))

    def test_average_clipped_losses_matches_sampling_even_with_opposite_signs(self):
        s = history([1, 2])
        data, _ = setup.stage([s], [pair(s, 1, .25)], [(s, 2)])
        for ratio in (.5, 1., 1.5):
            scores = torch.tensor([[np.log(ratio)-.5, -2.]], dtype=torch.float32, requires_grad=True)
            def evaluate(mode):
                val = surrogate(scores, torch.zeros(1), setup.treatment(data, mode).rows[:1]).sum()
                return torch.stack((val.detach(), torch.autograd.grad(val, scores)[0][0, 0]))
            got = evaluate('paired')
            torch.testing.assert_close(got, .25*evaluate('live')+.75*evaluate('extra'))
            if ratio > 1.2:
                self.assertAlmostEqual(got[0].item(), .25*1.2-.75*ratio, places=6)
                self.assertNotAlmostEqual(got[0].item(), -.5*ratio)

    def test_changed_group_ids_and_final_padding(self):
        a, b = history([1]*16+[2, 3, 5]), history([2, 3])
        data, _ = setup.stage([a, b], [pair(a, 17), pair(b, 1)], [(a, 3), (b, 3)])
        valid = torch.arange(16)[None, :] < torch.tensor([[3], [2]])
        rows = torch.where(valid, torch.tensor([[16], [19]])+torch.arange(16), 16)
        cache = SimpleNamespace(rows=rows, valid=valid, sequences=[a, b], targets=data.rows, length=16)
        batch = SimpleNamespace(cache=cache, ids=torch.tensor([0, 1]))
        for mode in ('live', 'paired', 'root'):
            d = setup.treatment(data, mode)
            self.assertTrue(torch.equal(d.gather(batch), d.host([(a, 16), (b, 0)])))
            batch.ids.copy_(torch.tensor([1, 0]))
            self.assertTrue(torch.equal(d.gather(batch), d.host([(b, 0), (a, 16)])))
            batch.ids.copy_(torch.tensor([0, 1]))

    def test_reject_missing_duplicate_and_misaligned_targets(self):
        a, b = history([1, 2, 3]), history([2, 3])
        for forks, schedule in [
                ([], [(a, 2)]), ([], [(a, 2), (a, 2)]),
                ([pair(a, 1)], [(a, 3), (b, 3)]),
                ([pair(a, 1), pair(a, 2)], [(a, 2), (b, 3)])]:
            with self.assertRaises(ValueError):
                setup.stage([a, b], forks, schedule)


if __name__ == '__main__':
    unittest.main()
