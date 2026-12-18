"""Check BF16 branching on CPU, including the failure mode of one shared cast."""
from copy import deepcopy
import unittest

import torch

from learning import update
from resident import Resident
from shared_cast import _TwinCast, shared_cast
from test_board_projection import model, trajectories


class SharedCastTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_one_allocation_two_gradient_edges(self):
        x = torch.ones((1, 1, 192), requires_grad=True)
        a, b = _TwinCast.apply(x)
        self.assertEqual(a.data_ptr(), b.data_ptr())
        one, small = torch.ones_like(a), torch.full_like(b, 1 / 1024)
        torch.autograd.backward((a, b), (one, small))
        self.assertTrue(torch.equal(x.grad, one.float() + small.float()))
        # BF16 summation then widening would round off the other block.
        self.assertFalse(torch.equal(x.grad, (one + small).float()))

    def test_two_pass_ppo_with_masks_prior_hosts_and_existing_moments(self):
        sequences, blocks = trajectories()
        net = model()
        net.configure_indexing('padding')
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6)
        cache = Resident(sequences, net.spec, 3, 'cpu', beliefs=False)
        def step(model, optimizer):
            return update(model, optimizer, blocks, 3, True, True, resident=cache)
        step(net, opt)
        with shared_cast(net) as stats:
            child, other = deepcopy((net, opt))
        # Cloning a probe cannot enable sharing once its scope has exited.
        inputs, h, *_ = cache.gather(blocks, 3, False)
        with torch.autocast('cpu', dtype=torch.bfloat16):
            grads = h.clone().requires_grad_()
            original = child(*inputs, grads, compute_belief=False)
        self.assertEqual(stats['pairs'], 0)
        self.assertTrue(original[0].isneginf().any())
        original[1].sum().backward()
        with shared_cast(net) as checks:
            copied = h.clone().requires_grad_()
            with torch.autocast('cpu', dtype=torch.bfloat16):
                actual = net(*inputs, copied, compute_belief=False)
            for i in (0, 1, 3):
                self.assertTrue(torch.equal(original[i], actual[i]))
            actual[1].sum().backward()
            self.assertTrue(torch.equal(grads.grad, copied.grad))
            for _ in range(2):
                self.assertTrue(torch.equal(step(child, other), step(net, opt)))
                for (name, a), b in zip(net.named_parameters(), child.parameters(), strict=True):
                    self.assertTrue(torch.equal(a, b), name)
                    if b.grad is not None:
                        self.assertTrue(torch.equal(a.grad, b.grad), name)
                    for k, x in other.state[b].items():
                        self.assertTrue(torch.equal(x, opt.state[a][k]), (name, k))
        self.assertEqual(checks['pairs'], 3)
        self.assertEqual(checks['frames'], 3 * len(h) * 3)
        self.assertEqual(checks['max_saved_bytes'], 2 * checks['elements'] // 3)

    def test_wrong_tensor_rejected_and_non_amp_and_inference_unchanged(self):
        sequences, blocks = trajectories()
        net = model()
        inputs, h, *_ = Resident(sequences, net.spec, 3, 'cpu', beliefs=False).gather(blocks, 3, False)
        with shared_cast(net) as stats:
            net(*inputs, h, compute_belief=False)
            with torch.no_grad(), torch.autocast('cpu', dtype=torch.bfloat16):
                net(*inputs, h, compute_belief=False)
            self.assertEqual(stats['pairs'], 0)
        x = torch.randn(3, 120, net.width, requires_grad=True)
        with self.assertRaisesRegex(ValueError, 'unchanged tensor'), shared_cast(net), \
                torch.autocast('cpu', dtype=torch.bfloat16):
            net.blocks[0].kv(x)
            net.blocks[2].kv(x.clone())
        self.assertEqual(net.blocks[0].kv(x).dtype, torch.float32)
