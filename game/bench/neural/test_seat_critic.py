"""Check which part of PPO receives Corp and Runner critic gradients."""
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_live
from encoder_graph import Plan
from encoder_pack import critic_input
from learning import update
from model import CHANGES
from resident import Resident, Schedule
from test_encoder_pack import fixture


LIBRARY = os.getenv('TRACE7_ENCODER_LIBRARY')


def backward(plan, net, opt, blocks):
    cache, args = plan.layout.cache, plan.args
    schedule = Schedule(cache, [blocks])
    stats = plan.update(net, opt, schedule.chunks[0], 16, True, args.bf16, args.entropy, args.kl_penalty,
                        resident=schedule, slots=dict(steps=0, board=0, actions=0), beliefs=False,
                        detached=False, hazard=None, runner_barrier=0., backward_only=True,
                        change_indices=torch.as_tensor(CHANGES, device=cache.device),
                        mechanics_weight=.2, critic_share=1., memory_credit=None)
    return stats, {name: p.grad for name, p in net.named_parameters()}


class SeatCriticTest(unittest.TestCase):
    def test_value_and_head_unchanged_but_seat_scales_only_shared_derivative(self):
        side = torch.tensor([[0], [1], [1], [0]])
        for dtype in (torch.float32, torch.bfloat16):
            x = torch.arange(12, dtype=dtype).reshape(4, 3).requires_grad_()
            head = torch.tensor([[1., -2., 3.]], dtype=dtype, requires_grad=True)
            self.assertIs(critic_input(x, side, (1., 1.)), x)
            for pair in ((1., .25), (.25, 1.), (.25, .25), (0., 1.)):
                v = critic_input(x, side, pair)
                self.assertTrue(torch.equal(v, x))
                trunk, value = torch.autograd.grad((v*head).sum() + x.sum(), (x, head))
                self.assertTrue(torch.equal(value, x.sum(0, keepdim=True)))
                scale = x.new_tensor(pair)[side]
                self.assertTrue(torch.equal(trunk, 1. + scale * head))

    def test_reject_bad_pairs_before_capture(self):
        for pair in ([1], [.25, 1., 1.], [True, 0], [1.01, 0.], [0., float('nan')]):
            with self.assertRaisesRegex(ValueError, 'critic shares'):
                Plan(None, SimpleNamespace(seat_critic=pair), False)

    @unittest.skipUnless(LIBRARY, 'Set TRACE7_ENCODER_LIBRARY for grouped PPO')
    def test_mixed_tail_matches_dense_ppo_with_independent_gradient_hook(self):
        net, seqs, blocks = fixture()
        args = SimpleNamespace(length=16, bf16=False, entropy=.003, kl_penalty=.2, seat_critic=[1., .25])
        host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        cache, plan = encoder_live.stage(host, 'cpu', args, LIBRARY)
        opt = torch.optim.AdamW(net.parameters())
        state = cache.gather(blocks, 16, False)[0][0]
        scale = torch.where(state[:, :1] == 0, 1., .25)
        self.assertEqual(scale.unique().tolist(), [.25, 1.])

        def route(_module, inputs):
            branch = inputs[0].clone()
            branch.register_hook(lambda grad: scale * grad)
            return branch,

        with net.value.register_forward_pre_hook(route):
            expected = update(net, opt, blocks, 16, True, False, args.entropy, args.kl_penalty,
                              beliefs=False, resident=cache, backward_only=True)
        gradients = {name: p.grad for name, p in net.named_parameters()}
        actual, packed = backward(plan, net, opt, blocks)
        self.assertEqual(plan.tail, 1)
        torch.testing.assert_close(actual, expected, atol=2e-5, rtol=2e-5)
        torch.testing.assert_close(packed, gradients, atol=3e-6, rtol=5e-4)
        args.seat_critic.reverse()
        with self.assertRaisesRegex(ValueError, 'Changed seat critic'):
            backward(plan, net, opt, blocks)

    @unittest.skipUnless(LIBRARY and torch.cuda.is_available(), 'Needs encoder library and CUDA')
    def test_replay_uses_current_seats_on_reordered_blocks(self):
        net, seqs, blocks = fixture()
        net.cuda()
        opt = torch.optim.AdamW(net.parameters())
        host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        args = SimpleNamespace(length=16, bf16=False, entropy=.003, kl_penalty=.2, seat_critic=[.25, 1.])
        cache, graph = encoder_live.stage(host, 'cuda', args, LIBRARY)
        cache.apos = torch.arange(24, device='cuda')
        eager = Plan(graph.layout, args, False)
        group = (blocks * 64)[:64]
        for order in (group, group[::-1]):
            expected = backward(eager, net, opt, order)
            actual = backward(graph, net, opt, order)
            torch.testing.assert_close(actual, expected, atol=1e-5, rtol=5e-4)
        self.assertEqual((graph.hits, len(graph.graphs)), (2, 1))


if __name__ == '__main__':
    unittest.main()
