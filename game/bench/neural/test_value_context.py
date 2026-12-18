"""Verify an independent value projection on the same recurrent observations."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, batch_rows, load, save
from seat_grad import trunk
from test_belief_loss import SPEC, seat
from train import make_optimizer


def options(separate):
    return SimpleNamespace(lr=3e-5, reset_optimizer=False, belief_mode=None, route_features=False,
                           separate_value_context=separate)


class ValueContextTest(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(234)
        torch.set_num_threads(1)
        rows = [r for side in (0, 1) for r in seat(side).rows]
        self.inputs = (*batch_rows(rows, 'cpu', SPEC), torch.randn(2, 16))
        self.net = Policy(SPEC, width=16, depth=2, mechanics=True)

    def test_clone_is_neutral_and_critic_share_stops_only_at_the_common_backbone(self):
        net = self.net
        original = net(*self.inputs)
        before = torch.get_rng_state()
        net.enable_value_context()
        self.assertTrue(torch.equal(before, torch.get_rng_state()))
        self.assertTrue(net.config['separate_value_context'])
        torch.testing.assert_close(net(*self.inputs), original, rtol=0, atol=0)
        shared = {id(p) for p in trunk(net)}
        self.assertFalse(shared.intersection(map(id, net.value_context.parameters())))
        value = net(*self.inputs, critic_share=0.)[1]
        value.sum().backward()
        self.assertIsNone(net.context[0].weight.grad)
        self.assertGreater(net.value_context[0].weight.grad.abs().sum(), 0)
        self.assertEqual(float(net.history.weight_ih_l0.grad.abs().sum()), 0.)
        net.zero_grad(set_to_none=True)
        net(*self.inputs)[1].sum().backward()
        self.assertGreater(net.history.weight_ih_l0.grad.abs().sum(), 0)
        net.zero_grad(set_to_none=True)
        net(*self.inputs)[0][:, 0].sum().backward()
        self.assertGreater(net.context[0].weight.grad.abs().sum(), 0)
        self.assertIsNone(net.value_context[0].weight.grad)

    def test_fork_and_resume_keep_distinct_adamw_moments_without_reordering_the_trunk(self):
        net = self.net
        old = make_optimizer(net, None, options(False))
        self.assertNotIn('separate_value_context', net.config)
        def step(model, opt):
            opt.zero_grad(set_to_none=True)
            scores, value, _, _ = model(*self.inputs)
            (scores[:, 0].sum() + value.sum()).backward()
            opt.step()

        step(net, old)
        with TemporaryDirectory() as folder:
            file = Path(folder) / 'point.pt'
            save(file, net, old, 1, teacher_free=True)
            fork, parent = load(file, SPEC, 'cpu')
            opt = make_optimizer(fork, parent, options(True))
            torch.testing.assert_close(net(*self.inputs), fork(*self.inputs), rtol=0, atol=0)
            for actor, critic in zip(fork.context.parameters(), fork.value_context.parameters(), strict=True):
                torch.testing.assert_close(opt.state[actor], opt.state[critic], rtol=0, atol=0)
                for key in ('exp_avg', 'exp_avg_sq', 'step'):
                    self.assertNotEqual(opt.state[actor][key].data_ptr(), opt.state[critic][key].data_ptr())
            step(fork, opt)
            self.assertFalse(torch.equal(fork.context[0].weight, fork.value_context[0].weight))
            save(file, fork, opt, 2, teacher_free=True)
            copy, state = load(file, SPEC, 'cpu')
            continued = make_optimizer(copy, state, options(True))
            step(fork, opt)
            step(copy, continued)
            torch.testing.assert_close(fork.state_dict(), copy.state_dict(), rtol=0, atol=0)
            torch.testing.assert_close(opt.state_dict(), continued.state_dict(), rtol=0, atol=0)
