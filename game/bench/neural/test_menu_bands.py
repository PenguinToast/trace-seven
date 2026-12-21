"""Legal query coverage, readout derivatives and route lifetime under PPO reshuffling."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from band_epoch import Plan
import encoder_graph
from menu_bands import Packed, learn, routing, slots
from model import Block
from resident import Schedule


class ReadoutBands(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        torch.manual_seed(1140)
        self.bands = ((3, 1), (2, 3), (2, 6))

    def test_each_boundary_matters_even_with_enough_total_slots(self):
        for sizes in ([1, 1, 2, 2, 2, 2, 2], [1, 1, 1, 1, 4, 4, 4]):
            self.assertLess(sum(sizes), slots(self.bands))
            self.assertIsNone(routing(sizes, self.bands))
        for sizes in ([1, 1, 1, 1, 3, 7, 1], [1, 1, 1, 1, 1, 1, 0], [2]*6, [1.7]*7):
            with self.assertRaises(ValueError):
                routing(sizes, self.bands)

    def test_fit_uses_weakest_batch_at_each_cut(self):
        rows = np.array([[1]*7+[3]*4+[5]*3+[6]*2, [1]*5+[3]*8+[6]*3])
        a = learn(rows, 6, quantum=2)
        self.assertEqual(a, learn(rows[::-1, ::-1], 6, quantum=2))
        self.assertLess(slots(a), rows.shape[1]*6)
        for v in rows:
            self.assertIsNotNone(routing(v, a))

    def test_two_orders_same_histogram_logits_effects_and_all_derivatives(self):
        layer = Block(32).double()
        policy = torch.nn.Linear(32, 2).double()
        effects = torch.nn.Linear(32, 14).double()
        x = torch.randn(7, 6, 32, dtype=torch.double, requires_grad=True)
        z = torch.randn(7, 8, 32, dtype=torch.double, requires_grad=True)
        params = [x, z, *layer.parameters(), *policy.parameters(), *effects.parameters()]
        sizes = np.array([6, 1, 1, 3, 2, 1, 4])
        bound = Packed.prepare(sizes, self.bands, 'cpu')
        for widths in (sizes, np.roll(sizes, 3)):
            updated = routing(widths, self.bands)
            bound.route.copy_(torch.from_numpy(updated))
            legal = torch.arange(6) < torch.tensor(widths)[:, None]
            answer = torch.tensor(widths)-1

            def evaluate(y):
                logits = policy(y)[..., 1].masked_fill(~legal, -torch.inf)
                selected = logits.log_softmax(1)[torch.arange(7), answer]
                pred = effects(y[torch.arange(7), answer])
                loss = selected.square().mean() + .2*pred.square().mean()
                grad = torch.autograd.grad(loss, params)
                self.assertEqual(torch.count_nonzero(grad[0][~legal]), 0)
                return logits, pred, loss, grad

            torch.testing.assert_close(evaluate(layer(x, z)), evaluate(bound.apply(layer, x, z)),
                                       rtol=1.e-10, atol=1.e-11)

    def test_reshuffle_overflow_then_reuse_preserves_one_route_address(self):
        seq = object()
        sizes = [3]*38+[9]*16+[16]*11
        info = torch.zeros(len(sizes), 6, dtype=torch.long)
        info[:, 3] = torch.tensor(sizes)
        c = SimpleNamespace(index={(id(seq), i): i for i in range(len(sizes))},
                            rows=torch.arange(len(sizes))[:, None].expand(-1, 16), info=info,
                            apos=torch.arange(16), shapes=[(64, k, False, 16) for k in sizes],
                            device=torch.device('cpu'), _counts=None, share_board=False, bound_links=False)
        layout = SimpleNamespace(cache=c, columns=[], widths=np.ones((len(sizes), 3), np.int32))
        plan = Plan(layout, SimpleNamespace(), False)
        plan.capture = True
        net = SimpleNamespace(readout=Block(32), interaction=None)
        reports = []

        def fake(current, net, opt, blocks, resident):
            if current.capture:
                route, = current.fixed.values()
                reports.append((route.route.data_ptr(), route.route.clone()))
            else:
                reports.append(None)
            resident.next += 1

        a = [(seq, i) for i in range(64)]
        with patch.object(encoder_graph.Plan, 'update', fake):
            for chunks in [[a, a[1:]+[(seq, 64)], a[::-1]], [a]]:
                schedule = Schedule(c, chunks)
                for chunk in schedule.chunks:
                    plan.update(net, None, chunk, resident=schedule)
        self.assertIsNone(reports[1])
        self.assertEqual({row[0] for row in reports if row}, {reports[0][0]})
        self.assertFalse(torch.equal(reports[0][1], reports[2][1]))
        self.assertTrue(torch.equal(reports[0][1], reports[3][1]))
        self.assertEqual([v['overflow'] for v in plan.reports], [1, 0])
        self.assertEqual([v['packed'] for v in plan.reports], [2, 1])


if __name__ == '__main__':
    unittest.main()
