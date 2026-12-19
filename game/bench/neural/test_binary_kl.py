"""E563 CPU checks. No rollouts, optimizer state from disk, or model files."""
from hashlib import sha256
from pathlib import Path
import random
import sys
import tarfile
from types import ModuleType, SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch
from torch.nn import functional as F

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import binary_kl as kl


ARCHIVE = HERE.parents[1]/'.neural/cloud-group-e549/inputs.tar.gz'


class BinaryPenalty(unittest.TestCase):
    def test_both_answer_orientations_match_dense_forward_and_gradients(self):
        # Include old point masses and a case where the live favorite has
        # rounded to 1, but the improbable alternative still has a finite logp.
        old = torch.tensor([[.17, .83], [.96, .04], [.4, .6], [1., 0.], [0., 1.]], dtype=torch.float64)
        scores = torch.tensor([[.2, .7], [1., -5.], [0., -1000.], [-3., .9], [6., -5.]],
                              dtype=torch.float64, requires_grad=True)
        live = scores.log_softmax(1)
        dense = F.kl_div(live, old, reduction='none').sum(1)
        expected = torch.autograd.grad(dense.sum(), scores, retain_graph=True)[0]
        for answer in (0, 1):
            choice = torch.full((len(old),), answer)
            picked, other, binary = kl.selections(live, choice, torch.full_like(choice, 2), torch.ones_like(choice))
            self.assertTrue(binary.all())
            recorded = old[:, answer].log().requires_grad_()
            actual = kl.exact(recorded, picked, other)
            grad, target_grad = torch.autograd.grad(actual.sum(), (scores, recorded),
                                                    retain_graph=True, allow_unused=True)
            self.assertIsNone(target_grad)
            torch.testing.assert_close(actual, dense, rtol=1e-13, atol=1e-13)
            torch.testing.assert_close(grad, expected, rtol=1e-13, atol=1e-13)

    def test_tiny_residual_after_bfloat16_and_zero_mass_endpoints(self):
        old = torch.tensor([-1.e-9, 0., -1000.], dtype=torch.bfloat16)
        scores = torch.tensor([[0., -600.], [0., -600.], [-600., 0.]], dtype=torch.bfloat16, requires_grad=True)
        live = scores.float().log_softmax(1)
        loss = kl.exact(old, live[:, 0], live[:, 1])
        p = torch.stack((old.double().exp(), -old.double().expm1()), 1)
        dense = F.kl_div(live.double(), p, reduction='none').sum(1)
        self.assertGreater(loss[0], 5e-7)
        torch.testing.assert_close(loss.double(), dense, rtol=1e-5, atol=1e-14)
        loss.sum().backward()
        self.assertTrue(scores.grad.isfinite().all())
        self.assertLess(scores.grad[0, 1], 0.)
        self.assertTrue((scores.grad[1:] == 0).all())

    def test_forced_only_width_one_never_indexes_a_second_action(self):
        logp = torch.zeros((3, 1), requires_grad=True)
        answer = torch.zeros(3, dtype=torch.long)
        chosen, alternative, binary = kl.selections(logp, answer, answer+1, torch.zeros(3))
        self.assertFalse(binary.any())
        torch.testing.assert_close(chosen, alternative)

    def test_noncanonical_source_is_rejected(self):
        with self.assertRaisesRegex(ValueError, 'Changed E549'):
            kl.inject((HERE/'learning.py').read_bytes() + b'\n')


def learner(source, name):
    module = ModuleType(name)
    with patch.dict(sys.modules, {name: module}):
        exec(compile(source, 'learning.py', 'exec'), vars(module))
    return module


@unittest.skipUnless(ARCHIVE.is_file(), 'Requires the local sealed E549 bundle')
class SealedPPO(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with tarfile.open(ARCHIVE, 'r|gz') as tar:
            entry = next(m for m in tar if m.name == '.neural/bounded-ab-source/bench/neural/learning.py')
            if not entry.isreg() or entry.size != 36792:
                raise ValueError('Unexpected E549 source')
            raw = tar.extractfile(entry).read()
        if sha256(raw).hexdigest() != kl.ORIGINAL:
            raise ValueError('Changed E549 source')
        adapted = kl.inject(raw)
        if adapted != kl.inject(raw):
            raise ValueError('Nondeterministic learner assembly')
        cls.stock = learner(raw, 'stock_e549')
        cls.experiment = learner(adapted, 'adapted_e563')

    def test_mixed_ppo_objective_and_diagnostics(self):
        from model import ACTION, BOARD
        from resident import Resident
        from test_learning import observation

        class Policy(torch.nn.Module):
            device = torch.device('cpu')
            effects = None
            spec = dict(dimensions=dict(board=BOARD, actions=ACTION))

            def __init__(self):
                super().__init__()
                self.scores = torch.nn.Parameter(torch.tensor([[.5, .1, 9.], [.1, .3, .7], [3., 9., 9.],
                                                               [1., .1, 9.], [-2., 1., 9.]]))
                self.value = torch.nn.Parameter(torch.zeros(5))

            def forward(self, state, board, actions, **kwargs):
                return self.scores.masked_fill(actions[:, :, 1] == 0, -torch.inf), self.value, None, None

        # Real resident gathers repeat the final binary menu at the padded
        # timestep. It must not contribute to any loss or metric.
        old = [[.8, .2], [.1, .4, .5], [1.], [.35, .65]]
        answers = [1, 2, 0, 0]
        rows = [observation(len(p)) for p in old]
        behavior = []
        for row, p, k in zip(rows, old, answers, strict=True):
            row[2] = k
            behavior.append((np.log(p[k]), 0., np.zeros(8, np.float32)))
        seq = self.stock.Sequence(rows, 1, behavior, np.array([.2, -.1, .3, .2], np.float32),
                                  np.array([.12, -.21, 1., -.15], np.float32))
        cache = Resident([seq], Policy.spec, 5, 'cpu', beliefs=False)

        def epoch(module, **options):
            net = Policy()
            opt = torch.optim.SGD(net.parameters(), lr=0.)
            args = SimpleNamespace(length=5, batch=5, entropy=.003, kl_penalty=.2, **options)
            metrics = module.epoch(net, opt, [seq], args, random.Random(0), rl=True, resident=cache)
            return metrics, net.scores.grad, net.value.grad

        baseline = epoch(self.stock)
        torch.testing.assert_close(epoch(self.experiment), baseline, atol=0, rtol=0)
        metrics, grad, critic = epoch(self.experiment, binary_kl=True)
        self.assertEqual(metrics, baseline[0])
        self.assertEqual((metrics['steps'], metrics['choices']), (4, 3))
        torch.testing.assert_close(critic, baseline[2], atol=0, rtol=0)
        self.assertFalse(torch.allclose(grad[0], baseline[1][0]))
        torch.testing.assert_close(grad[1], baseline[1][1], atol=0, rtol=0)
        self.assertTrue((grad[[2, 4]] == 0).all())
        net = Policy()
        losses = []
        for i in (0, 1, 3):
            p = torch.tensor(old[i])
            logp = net.scores[i, :len(p)].log_softmax(0)
            change = logp[answers[i]] - p[answers[i]].log()
            ratio, a = change.exp(), seq.advantages[i]
            policy = -torch.minimum(ratio*a, ratio.clamp(.8, 1.2)*a) + .003*(logp.exp()*logp).sum()
            penalty = F.kl_div(logp, p, reduction='sum') if len(p) == 2 else ratio - 1 - change
            losses.append(policy + .2*penalty)
        expected = torch.autograd.grad(torch.stack(losses).mean(), net.scores)[0]
        torch.testing.assert_close(grad, expected, atol=2e-7, rtol=1e-6)


if __name__ == '__main__':
    unittest.main()
