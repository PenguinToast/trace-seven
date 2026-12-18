"""Standalone CPU checks for seat-local attention and its rollout state."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from recent import Recent


def sample(seats=2, turns=19):
    n = seats * turns
    context = torch.randn(n, 32)
    state = torch.randint(-2, 25, (n, 48), dtype=torch.int32)
    state[:, 0] = torch.arange(seats).repeat_interleave(turns) % 2
    chosen = torch.randint(0, 128, (n,))
    legal = torch.arange(9) < torch.randint(1, 10, (n, 1))
    return context, state, chosen, legal, torch.zeros(seats, Recent.extra)


class RecentTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(37)

    def test_exact_token_layout_and_ignored_fields(self):
        net = Recent(32)
        torch.nn.init.eye_(net.out.weight)
        context, state, chosen, legal, history = sample(2, 4)
        residual, after = net(context, state, chosen, legal, history)
        self.assertEqual((net.kind, net.extra), ('recent', 256))
        self.assertFalse(history.any())
        self.assertEqual(after.dtype, torch.float32)
        self.assertFalse(after.view(2, 8, 32)[:, :4].any())
        words = after.view(2, 8, 32)[:, 4:].reshape(8, 32)
        self.assertTrue(torch.equal(words[:, :29], state[:, [*range(25), 26, 27, 38, 39]]))
        self.assertTrue(torch.equal(words[:, 29], chosen))
        self.assertTrue(torch.equal(words[:, 30], legal.sum(1)))
        self.assertTrue((words[:, 31] == 1).all())
        # A different temporary address, profile-only facts and the order
        # and padding of legal moves cannot enter the rolling window.
        state[:, [25, *range(28, 38), *range(40, 48)]] += 10
        menu = torch.cat((legal.flip(1), torch.zeros_like(legal)), dim=1)
        torch.testing.assert_close(net(context, state, chosen, menu, history), (residual, after), rtol=0, atol=0)

    def test_only_eight_earlier_steps_in_this_seat_can_influence_the_read(self):
        net = Recent(32)
        # Uniform weight on valid keys plus the zero sentinel.
        with torch.no_grad():
            net.query.weight.zero_()
            net.kv.weight[32:].copy_(torch.eye(32))
            net.out.weight.copy_(torch.eye(32))
        context, state, chosen, legal, history = sample(2, 12)
        state = state.float().requires_grad_()
        result, _ = net(context, state, chosen, legal, history)
        self.assertFalse(result[[0, 12]].any())
        # Row 22 is local step ten in the second seat. Exclude steps
        # zero and one, the current step, the future, and the entire first seat.
        torch.testing.assert_close(result[22, 29], chosen[14:22].float().asinh().sum() / 9)
        result[22, 5].backward()
        self.assertEqual(state.grad[:, 5].nonzero().flatten().tolist(), list(range(14, 22)))
        chosen[22:] = 0
        changed, _ = net(context, state.detach(), chosen, legal, history)
        self.assertTrue(torch.equal(result[:23], changed[:23]))
        self.assertFalse(torch.equal(result[23], changed[23]))

    def test_zero_start_nonempty_gradients_and_safe_empty_window(self):
        for amp in (False, True):
            net = Recent(32)
            inputs = sample(2, 5)
            with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                delta, _ = net(*inputs)
            self.assertFalse(delta.any())
            delta.sum().backward()
            self.assertTrue(net.out.weight.grad.any())
            torch.nn.init.eye_(net.out.weight)
            for steps in (1, 5):
                net.zero_grad(set_to_none=True)
                context, state, chosen, legal, history = sample(2, steps)
                history.view(2, 8, 32)[:, :, :-1] = float('nan')  # invalid slots are inert
                with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                    out, tail = net(context, state, chosen, legal, history)
                self.assertTrue(torch.isfinite(tail).all())
                self.assertEqual(bool(out.any()), steps > 1)
                out.sum().backward()
                for name, parameter in net.named_parameters():
                    self.assertIsNotNone(parameter.grad, name)
                    self.assertTrue(torch.isfinite(parameter.grad).all(), name)
                    self.assertEqual(bool(parameter.grad.any()), steps > 1, name)

    @torch.inference_mode()
    def test_whole_short_blocks_and_single_steps_match_after_nonempty_prefix(self):
        net = Recent(32).eval()
        torch.nn.init.eye_(net.out.weight)
        *rows, _ = sample()
        _, before = net(*sample(2, 3))

        def run(size):
            outputs, history = [], before
            for j in range(0, 19, size):
                step = [x.unflatten(0, (2, 19))[:, j:j+size].flatten(0, 1) for x in rows]
                out, history = net(*step, history)
                outputs.append(out.reshape(2, -1, 32))
            return torch.cat(outputs, dim=1), history

        rng = torch.get_rng_state()
        for amp in (False, True):
            with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                expected, history = run(19)
                for size in (1, 7, 16):
                    actual, tail = run(size)
                    self.assertEqual(tail.dtype, torch.float32)
                    self.assertTrue(torch.equal(history, tail))
                    torch.testing.assert_close(actual, expected)
        self.assertTrue(torch.equal(torch.get_rng_state(), rng))


if __name__ == '__main__':
    unittest.main()
