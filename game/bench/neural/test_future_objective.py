"""A detached forecast must have no optimizer or gradient influence on PPO."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from future_objective import Forecast, KINDS


def run(mode):
    torch.manual_seed(899)
    model = torch.nn.Linear(7, 8)
    opt = torch.optim.AdamW(model.parameters(), lr=.003)
    head = Forecast(8, mode, 'cpu') if mode else None
    first = None
    for i in range(6):
        opt.zero_grad(set_to_none=True)
        x = model(torch.randn(24, 7))
        y = torch.randn(24, KINDS)*100
        eligible = torch.arange(24) % 2 == 1
        loss = x.square().mean()
        if head:
            cost, _ = head.objective(x, y, eligible)
            loss = loss + cost
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.)
        if head:
            norm = head.step()
            if i == 0:
                first = deepcopy(head.state_dict())
                assert norm > 1.
        opt.step()
    return model, opt, first, head


class ForecastTest(unittest.TestCase):
    def test_no_probe_effect_even_when_independent_clipping_binds(self):
        original, adam, _, _ = run(None)
        probe, control, first, _ = run('probe')
        shared, _, other, _ = run('shared')
        self.assertTrue(all(torch.equal(a, b) for a, b in zip(original.parameters(), probe.parameters())))
        for slot, moments in adam.state_dict()['state'].items():
            for k, value in moments.items():
                self.assertTrue(torch.equal(value, control.state_dict()['state'][slot][k]))
        self.assertTrue(all(torch.equal(first[k], other[k]) for k in first))
        self.assertFalse(torch.equal(probe.weight, shared.weight))

    def test_mask_and_continuation(self):
        head = Forecast(3, 'shared', 'cpu')
        x = torch.ones(3, 3, requires_grad=True)
        eligible = torch.tensor([True, False, True])
        y = torch.ones((3, KINDS))
        y[1] = 1234
        for _ in range(2):
            loss, totals = head.objective(x, y, eligible)
            loss.backward()
            head.step()
        self.assertEqual(totals[0].item(), 2)
        self.assertEqual(totals[2].item(), 2*KINDS)
        self.assertTrue(torch.equal(x.grad[1], torch.zeros(3)))
        self.assertGreater(x.grad[0].abs().sum().item(), 0)
        saved = head.snapshot(0)
        restored = Forecast(3, 'shared', 'cpu', start=1, saved=saved)
        for h in (head, restored):
            h.objective(x, y, eligible)[0].backward()
            h.step()
        self.assertTrue(torch.equal(head.weight, restored.weight))
        self.assertTrue(torch.equal(head.bias, restored.bias))
        with self.assertRaises(ValueError):
            Forecast(3, 'probe', 'cpu', start=1, saved=saved)
        saved['opt']['state'][0]['exp_avg'].fill_(float('nan'))
        with self.assertRaises(ValueError):
            Forecast(3, 'shared', 'cpu', start=1, saved=saved)


if __name__ == '__main__':
    unittest.main()
