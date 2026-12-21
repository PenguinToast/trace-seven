"""Ensure E1086 measures true sequential steps and charges Corp losses."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import trajectory_transfer as study


class Learning:
    @staticmethod
    def update(net, opt, target, *args, backward_only, **kwargs):
        assert backward_only
        opt.zero_grad(set_to_none=True)
        (net.weight-target).square().sum().backward()


class SequenceTests(unittest.TestCase):
    def test_sequence_matches_plain_adamw_with_one_initial_intervention(self):
        net = torch.nn.Linear(2, 1, bias=False, dtype=torch.float64)
        with torch.no_grad():
            net.weight.copy_(torch.tensor([[.4, .8]]))
        opt = torch.optim.AdamW(net.parameters(), lr=.05, betas=(.7, .92), foreach=False)
        Learning.update(net, opt, .1, backward_only=True)
        opt.step()
        before = net.weight.detach().clone()
        state = deepcopy(opt.state_dict())
        for retain in [1., .25]:
            targets = [.5, -4., .8, .2]
            observed, report = study.trajectory(net, state, Learning, targets, retain)
            self.assertTrue(torch.equal(net.weight, before))
            self.assertIsNone(net.weight.grad)
            self.assertEqual(report['steps'], len(targets))
            self.assertGreater(report['clipped'], 0)
            reference = deepcopy(net)
            adam = torch.optim.AdamW(reference.parameters())
            adam.load_state_dict(deepcopy(state))
            adam.state[reference.weight]['exp_avg'].mul_(retain)
            for target in targets:
                Learning.update(reference, adam, target, backward_only=True)
                torch.nn.utils.clip_grad_norm_(reference.parameters(), 1.)
                adam.step()
            expected = (reference.weight.detach()-before).flatten()
            self.assertTrue(torch.equal(observed, expected))
        self.assertTrue(torch.equal(state['state'][0]['exp_avg'], opt.state[net.weight]['exp_avg']))
        self.assertEqual(state['state'][0]['step'].item(), 1.)
        with self.assertRaises(RuntimeError):
            study.trajectory(net, state, Learning, [.5, float('nan')], .25)
        self.assertTrue(torch.equal(net.weight, before))
        self.assertIsNone(net.weight.grad)

    def test_charge_corp_losses_but_no_credit_for_corp_gains(self):
        self.assertEqual(study.gains(dict(runner=[2., -1.], corp=[-3., 7.])), [-1., -1.])
        with self.assertRaises(ValueError):
            study.gains(dict(runner=[1., 2.], corp=[3.]))
        with self.assertRaises(ValueError):
            study.gains(dict(runner=[1., 2.], corp=[3., float('nan')]))


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
