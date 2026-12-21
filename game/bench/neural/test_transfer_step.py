"""CPU checks for AdamW first-moment intervention and policy movement matching."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_step as experiment


class TransferTests(unittest.TestCase):
    def test_retention_changes_only_incoming_first_moment(self):
        p = torch.nn.Parameter(torch.tensor([.8, -.3], dtype=torch.float64))
        opt = torch.optim.AdamW([p], lr=.02, betas=(.7, .95), weight_decay=.1)
        p.grad = p.new_tensor([-.5, .4])
        opt.step()
        saved = deepcopy(opt.state_dict())
        first = saved['state'][0]['exp_avg'].clone()
        second = saved['state'][0]['exp_avg_sq'].clone()
        before = p.detach().clone()
        p.grad = p.new_tensor([.3, -.8])
        results = {}
        for name, keep in experiment.ARMS.items():
            with torch.no_grad():
                p.copy_(before)
            experiment.restore(opt, saved, keep)
            opt.step()
            results[name] = p.detach().clone()
            torch.testing.assert_close(opt.state[p]['exp_avg'], .7*keep*first + .3*p.grad)
            torch.testing.assert_close(opt.state[p]['exp_avg_sq'], .95*second + .05*p.grad.square())
            self.assertEqual(opt.state[p]['step'].item(), 2)
        self.assertTrue(torch.equal(first, saved['state'][0]['exp_avg']))
        self.assertTrue(torch.equal(second, saved['state'][0]['exp_avg_sq']))
        self.assertEqual(saved['state'][0]['step'].item(), 1)
        self.assertFalse(torch.equal(results['ordinary'], results['clear']))
        torch.testing.assert_close(results['quarter'], .25*results['ordinary'] + .75*results['clear'])
        with self.assertRaises(ValueError):
            experiment.restore(opt, saved, 1.5)

    def test_matching_depends_on_exact_kl_only(self):
        for sign in (1, -1):
            def scores(scale):
                return np.array([[sign*scale, sign, scale**2], [0., -sign, 3*scale**2]])
            raw, trial, factor = experiment.match(scores, 18.)
            self.assertEqual(factor, 3.)
            np.testing.assert_array_equal(raw, scores(1.))
            np.testing.assert_array_equal(trial, scores(3.))
        with self.assertRaises(ValueError):
            experiment.match(lambda s: np.zeros((2, 3)), 1.)
        with self.assertRaises(ValueError):
            experiment.match(lambda s: np.ones((2, 3)), 2.)


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
