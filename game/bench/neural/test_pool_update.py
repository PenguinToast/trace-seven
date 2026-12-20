"""Check the distinction between two independent proposals and small serial steps."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pool_update import Pair, install, midpoint, signature


class TestPool(unittest.TestCase):
    def state(self, value, age, index):
        model = {'policy': torch.tensor([float(value)]), 'value': torch.tensor([-float(value)])}
        return dict(model=model, optimizer={'age': age}, step=2*(index+1))

    def test_current_policy_shared_private_moments_alternate(self):
        current = Pair('merge', 'parent', self.state(4, 7, -1))
        current.accept('first', self.state(6, 9, 0))
        weights, opt, proof = current.next_step()
        self.assertEqual((weights['policy'].item(), opt['age'], proof['optimizer']), (4, 7, 'parent'))
        current.accept('second', self.state(12, 10, 1))
        weights, opt, proof = current.next_step()
        self.assertEqual((weights['policy'].item(), weights['value'].item(), opt['age']), (9, -9, 9))
        self.assertEqual(proof['optimizer'], 'first')
        current.accept('third', self.state(2, 15, 2))
        weights, opt, proof = current.next_step()
        self.assertEqual((weights['policy'].item(), opt['age'], proof['optimizer']), (9, 10, 'second'))
        current.accept('fourth', self.state(4, 16, 3))
        self.assertEqual(current.weights['policy'].item(), 3)
        self.assertIsNone(current.pending)
        with self.assertRaises(ValueError):
            current.accept('fourth', self.state(4, 16, 3))

    def test_half_uses_a_single_serial_history(self):
        current = Pair('half', 'parent', self.state(4, 7, -1))
        for i, raw in enumerate([6, 13, 1]):
            current.accept(str(i), self.state(raw, 8+i, i))
            weights, opt, proof = current.next_step()
            self.assertEqual((weights['policy'].item(), opt['age'], proof['optimizer']),
                             ([5, 9, 5][i], 8+i, str(i)))

    def test_finite_midpoint_without_fp32_overflow(self):
        m = torch.finfo(torch.float32).max
        self.assertEqual(midpoint({'a': torch.tensor(m)}, {'a': torch.tensor(m)})['a'].item(), m)
        with self.assertRaises(ValueError):
            midpoint({'a': torch.tensor(m)}, {'a': torch.tensor(torch.inf)})

    def test_restore_preserves_graph_addresses_and_private_snapshots(self):
        net = torch.nn.Linear(2, 2)
        opt = torch.optim.AdamW(net.parameters(), lr=.01)
        def advance():
            opt.zero_grad()
            net(torch.ones(1, 2)).sum().backward()
            opt.step()

        def addresses():
            return [x.data_ptr() for x in net.parameters()] + [
                x.data_ptr() for row in opt.state.values() for x in row.values()]

        advance()
        first = deepcopy((net.state_dict(), opt.state_dict()))
        pointers = addresses()
        expected = signature(*first)
        advance()
        self.assertNotEqual(expected, signature(net.state_dict(), opt.state_dict()))
        self.assertEqual(install(net, opt, *first), expected)
        self.assertEqual(addresses(), pointers)
        advance()
        self.assertEqual(expected, signature(*first))
        first[1]['param_groups'][0]['lr'] = .2
        with self.assertRaises(ValueError):
            install(net, opt, *first)


if __name__ == '__main__':
    unittest.main()
