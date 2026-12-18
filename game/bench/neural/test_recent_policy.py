"""Keep the seat's raw recent decisions separate from the GRU and other games."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ensemble import Ensemble
from inference import RolloutGraphs
from model import Policy, state_width
from native_forward import Forward
from test_native_forward import request
from test_relations import SPEC, sample


class RecentPolicyTest(unittest.TestCase):
    def test_neutral_fork_then_causal_policy_updates(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(189)
            net = Policy(SPEC, width=16, depth=2, mechanics=True)
            state, board, actions, hidden = sample()
            base = net(state, board, actions, hidden)
            child = deepcopy(net)
            rng = torch.get_rng_state()
            child.enable_relation_attention('recent')
            self.assertTrue(torch.equal(rng, torch.get_rng_state()))
            self.assertEqual((state_width(net), state_width(child)), (16, 272))
            with self.assertRaisesRegex(ValueError, 'complete seat history'):
                child(state, board, actions, hidden)
            start = torch.cat((hidden, torch.zeros(2, 256)), dim=1)
            out = child(state, board, actions, start)
            torch.testing.assert_close((*out[:3], out[3][:, :16]), base, rtol=0, atol=0)
            out[1].sum().backward()
            self.assertGreater(child.relation.out.weight.grad.abs().sum(), 0)
            self.assertTrue(all(p.grad is not None for p in child.relation.parameters()))
            torch.nn.init.normal_(child.relation.out.weight)
            # Answer changes cannot enter any prediction or stored history.
            left = child(state, board, actions, start, selected=torch.zeros(6, dtype=torch.long))
            right = child(state, board, actions, start, selected=torch.ones(6, dtype=torch.long))
            torch.testing.assert_close(left[:4], right[:4], rtol=0, atol=0)
            self.assertFalse(torch.equal(left[1], base[1]))
            # Split after one decision per seat, as a rollout or a PPO cut would.
            first = torch.tensor([0, 3])
            later = torch.tensor([1, 2, 4, 5])
            partial = child(state[first], board[first], actions[first], start)
            tail = child(state[later], board[later], actions[later], partial[3])
            for whole, suffix in zip(left[:3], tail[:3]):
                torch.testing.assert_close(whole[later], suffix, atol=2e-6, rtol=2e-5)
            torch.testing.assert_close(left[3], tail[3])

    @torch.inference_mode()
    def test_reused_native_slots_belong_to_their_deal_and_seat(self):
        net = Policy(SPEC, width=16, depth=2, relation_attention='recent').eval()
        torch.nn.init.normal_(net.relation.out.weight)
        a = request(0, 'corp', 5, 4)
        b = request(0, 'runner', 6, 3)
        c = request(1, 'corp', 4, 2)
        for optimized in (False, True):
            runner = Forward(net, None, 2, optimized=optimized)
            for batch, counts in [([a, c], [0, 0]), ([b, a], [0, 1]), ([c, b], [1, 1]), ([a], [2])]:
                _, _, prior, _ = runner.step(batch, bf16=False)
                seen = prior[:, 16:].view(len(batch), 8, 32)[:, :, -1]
                self.assertEqual(seen.sum(1).tolist(), counts)
            fresh = Forward(net, None, 2, optimized=optimized)
            self.assertEqual(fresh.step([a], bf16=False)[2].count_nonzero(), 0)

    @torch.inference_mode()
    def test_ensemble_keeps_separate_state_for_ordinary_and_recent_members(self):
        base = Policy(SPEC, width=16, depth=2).eval()
        recent = deepcopy(base)
        recent.enable_relation_attention('recent')
        net = Ensemble(base, recent, 'logits', 1.)
        state, board, actions, _ = sample()
        hidden = torch.zeros(6, state_width(net))
        for _ in range(3):
            _, _, _, hidden = net(state, board, actions, hidden)
            torch.testing.assert_close(hidden[:, :16], hidden[:, 16:32], rtol=0, atol=0)
        self.assertEqual(hidden.shape, (6, 288))
        self.assertEqual(hidden[:, 32:].view(6, 8, 32)[:, :, -1].sum(), 18)

    @unittest.skipUnless(torch.cuda.is_available(), 'CUDA hardware required')
    @torch.inference_mode()
    def test_replayed_recent_window_matches_eager_after_slot_reassignment(self):
        net = Policy(SPEC, width=32, depth=2, relation_attention='recent').cuda().eval()
        torch.nn.init.normal_(net.relation.out.weight, std=.03)
        eager = Forward(net, None, 2, optimized=True)
        graph = Forward(net, RolloutGraphs(net, bf16=True), 2, optimized=True)
        a = request(0, 'corp', 5, 4)
        b = request(1, 'runner', 6, 3)
        for batch in ([a, b], [b, a], [a], [b], [a, b]):
            got = graph.step(batch, bf16=True)
            expected = eager.step(batch, bf16=True)
            torch.testing.assert_close(got[:3], expected[:3], rtol=.025, atol=.005)
            torch.testing.assert_close(got[2][:, 32:], expected[2][:, 32:], rtol=0, atol=0)


if __name__ == '__main__':
    unittest.main()
