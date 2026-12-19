"""CPU checks for the exploratory policy, both collectors and both PPO passes."""
from collections import Counter
from hashlib import sha256
import math
from pathlib import Path
import runpy
import sys
from types import ModuleType, SimpleNamespace
import unittest
from unittest.mock import patch

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import tail_policy as tail
from test_learning import observation


def injected(name):
    # Exercise the same hooks in a checkout even when its engine has
    # moved past E428. Production injection accepts the original pins only.
    data = (HERE / name).read_bytes().replace(b'\r\n', b'\n')
    with patch.dict(tail.ORIGINAL, {name: sha256(data).hexdigest()}):
        source = tail.inject(name, data)
    module = ModuleType('fixture_' + name[:-3])
    exec(source, module.__dict__)
    return module


class Binary(torch.nn.Module):
    device = torch.device('cpu')
    effects = spec = None
    width = 1

    def __init__(self):
        super().__init__()
        self.scores = torch.nn.Parameter(torch.tensor([[0., -12.]]))

    def forward(self, state, board, actions, hidden, **kwargs):
        return self.scores.expand(len(state), -1), torch.zeros(len(state)), None, hidden


class TailPolicyTest(unittest.TestCase):
    def test_preserves_logits_counts_only_legal_and_bounds_extra_mass(self):
        x = torch.tensor([[5., 5., 4.12345, -5., -24., -torch.inf]])
        z = tail.logits(x)
        self.assertTrue(torch.equal(z[:, :3], x[:, :3]))
        self.assertTrue(torch.equal(z[:, :5], tail.logits(x[:, :5])))
        self.assertTrue(z[0, 3] > z[0, 4] > x[0, 4])
        k = math.log(50 * 5)
        self.assertAlmostEqual(z[0, 3].item(), 5 - k - math.log1p(10 - k), places=6)
        p = tail.log_probs(x).exp()
        self.assertLess(p[0, 3:].sum().item(), .02)
        self.assertEqual(p[0, -1].item(), 0.)
        torch.testing.assert_close(p, z.softmax(1))
        self.assertTrue(torch.equal(tail.log_probs(x, False), x.log_softmax(1)))
        order = [3, 1, 4, 5, 0, 2]
        self.assertTrue(torch.equal(z[:, order], tail.logits(x[:, order])))

    def test_padding_forced_and_tied_gradients(self):
        x = torch.tensor([[-torch.inf, -torch.inf, -torch.inf],
                          [17., -torch.inf, -torch.inf],
                          [8., 8., -12.]], dtype=torch.bfloat16, requires_grad=True)
        p = tail.log_probs(x)
        self.assertEqual(p.dtype, torch.float32)
        self.assertTrue(torch.equal(p.isneginf(), x.isneginf()))
        self.assertEqual(p[1, 0], 0.)
        (p[2, 2] + p[:2].exp().sum()).backward()
        self.assertTrue(torch.isfinite(x.grad).all())
        self.assertFalse(x.grad[:2].count_nonzero())
        self.assertGreater(x.grad[2, 2], 0.)
        self.assertEqual(x.grad[2, 0], x.grad[2, 1])

    def test_no_flat_tail_and_no_mask_gradient(self):
        x = torch.tensor([[2., -10., -torch.inf]], requires_grad=True)
        logp = tail.log_probs(x)
        logp[0, 1].backward()
        slope = (1 - logp[0, 1].exp().item()) / (1 + 12 - math.log(100))
        torch.testing.assert_close(x.grad, torch.tensor([[-slope, slope, 0.]]))
        self.assertTrue(torch.equal(tail.logits(x, enabled=False), x))
        with self.assertRaises(ValueError):
            tail.logits(torch.empty(2, 0))

    def test_pins_and_switch_scope(self):
        for name in tail.ORIGINAL:
            with self.assertRaisesRegex(ValueError, 'E428'):
                tail.inject(name, b'wrong package')
        other = runpy.run_path(str(HERE / 'tail_policy.py'))
        self.assertFalse(tail._active.get())
        with self.assertRaisesRegex(RuntimeError, 'stop'):
            with other['training']():
                self.assertTrue(tail._active.get())
                with tail.training(False):
                    self.assertFalse(tail._active.get())
                self.assertTrue(tail._active.get())
                raise RuntimeError('stop')
        self.assertFalse(tail._active.get())

    def test_actor_and_ppo_match_and_evaluation_does_not_change(self):
        arena, learning = injected('arena.py'), injected('learning.py')
        net = Binary()
        seat = (0, 'runner')
        memory = SimpleNamespace(step=lambda *a, **kw: (net.scores, torch.zeros(1), torch.zeros(1, 1), 0.))

        def play(packed, pinned, record=True):
            rng = SimpleNamespace(getrandbits=lambda bits: int(.9999 * 2**bits))
            pending = {}
            batch = [dict(i=0, side=seat[1], pilot='net', row=observation(2, side=1).tobytes())]
            with torch.no_grad():
                move, = arena._decide(batch, dict(net=net), memory if packed else {}, pending,
                                      {seat: rng}, record, Counter(), False, 1., record_menu=record,
                                      packed_rollout=packed, readback=arena._Readback(net.device) if pinned else None)
            if not record:
                return move
            row, old, value, hidden, menu = pending[seat][0]
            self.assertEqual(move, row[2])
            self.assertEqual(old, menu[move])
            return move, learning.Sequence([row], 1, [(old, value, hidden)])

        for packed, pinned in [(False, False), (True, False), (True, True)]:
            self.assertEqual(play(packed, pinned)[0], 0)
            with tail.training():
                move, seq = play(packed, pinned)
                self.assertEqual(move, 1)
                self.assertEqual(seq.behavior[0][0], tail.log_probs(net.scores)[0, 1].item())
                self.assertEqual(play(False, False, record=False), 0)
        learning.credit(seq, .8, .95)
        optimizer = torch.optim.SGD(net.parameters(), lr=.01)
        with tail.training():
            for i in range(2):
                metrics = learning.update(net, optimizer, [(seq, 0)], 2, True, False, bonus=0.)
                self.assertTrue(metrics.isfinite().all())
                if not i:
                    self.assertEqual(metrics[6], 0.)  # exact unit ratio
                    self.assertEqual(metrics[2], -1.)
                self.assertLess(net.scores.grad[0, 1], 0.)


if __name__ == '__main__':
    unittest.main()
