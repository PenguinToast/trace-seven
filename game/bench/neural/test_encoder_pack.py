"""The grouped encoder is a training optimization, including the backward pass."""
import os
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from encoder_pack import Layout, forward, build
from encoder_graph import Batch, capacity
from learning import credit
from model import Policy
from resident import Resident
from test_belief_loss import SPEC
from test_move_packing import rollout
from test_union_pack import sample


LIBRARY = os.getenv('TRACE7_UNION_LIBRARY')


def fixture():
    seqs, _ = rollout()
    for seq in seqs:
        # Include a full history, a second block, a mid-block reveal, two
        # duplicate legal moves, and a step with no previous choice.
        seq.rows = [r.copy() for r in seq.rows*4]
        seq.behavior = [(0., .1, np.full(192, .2, np.float32)) for _ in seq.rows]
        for i, row in enumerate(seq.rows):
            pieces = row[52:52+32*row[0]].reshape(-1, 32)
            moves = row[52+32*row[0]:-row[0]].reshape(-1, 36)
            if i == 0:
                pieces[8, 1] = 11
            if len(moves) > 3:
                moves[2] = moves[0]
            if i >= 8:
                pieces[4, 0] = 4  # no earlier piece has this design
        credit(seq, .8, .95)
    torch.manual_seed(627)
    spec = dict(SPEC, profile='manual-compact-9-pass', cardIds=[*SPEC['cardIds'], 'afterimage'])
    net = Policy(spec, width=192, depth=3, mechanics=True)
    return net, seqs, [(s, k) for k in (16, 0) for s in reversed(seqs) if len(s.rows) > k]


class EncoderTest(unittest.TestCase):
    def test_capacity_bounds_all_three_tables_and_menu(self):
        for axis in range(4):
            dims = [208, 96, 320, 24]
            self.assertEqual(capacity(64, dims), tuple(dims))
            dims[axis] += 1
            self.assertIsNone(capacity(64, dims))
        self.assertIsNone(capacity(63, (101, 25, 0, 10)))

    def test_refuse_wrong_strides_and_invalid_schedule_before_ffi(self):
        p, a, info, indices = sample()
        with self.assertRaisesRegex(ValueError, 'table'):
            build(p[::-1], a, info, indices, None)
        with self.assertRaisesRegex(ValueError, 'history'):
            build(p, a, info, indices-1, None)

    @unittest.skipUnless(LIBRARY, 'Set TRACE7_UNION_LIBRARY to the E627 build')
    def test_forward_all_parameter_gradients_and_no_future_reveal(self):
        net, seqs, blocks = fixture()
        cache = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        inputs, hidden, _, chosen, *_ = cache.gather(blocks, 16, False)
        data = Layout(cache, cache, LIBRARY).gather(blocks, inputs[2].size(1))
        base = net(*inputs, hidden, chosen, compute_belief=False)
        fast = forward(net, data, *inputs, hidden, chosen)
        for i in (0, 1, 3, 4):
            torch.testing.assert_close(base[i], fast[i], rtol=2e-5, atol=2e-6)
        # The last group starts at step zero. Neither the policy nor
        # the value of its first eight observations may read design 4.
        first = slice(-16, -8)
        score = fast[0][first, 0].sum() + fast[1][first].sum()
        grad, = torch.autograd.grad(score, net.design.weight, retain_graph=True)
        self.assertEqual(grad[4].abs().max().item(), 0.)
        self.assertGreater(grad[:4].abs().max().item(), 0.)
        params = tuple(net.parameters())
        def gradients(values):
            loss = sum(t.masked_fill(t.isneginf(), 0.).square().mean() for t in values if t is not None)
            return torch.autograd.grad(loss, params, allow_unused=True)
        dense, packed = gradients(base), gradients(fast)
        for x, y in zip(dense, packed, strict=True):
            torch.testing.assert_close(x, y, rtol=5e-4, atol=3e-6)
        design = next(y for p, y in zip(params, packed) if p is net.design.weight)
        self.assertGreater(design[4].abs().max().item(), 0.)

    @unittest.skipUnless(LIBRARY, 'Set TRACE7_UNION_LIBRARY to the E627 build')
    def test_padded_batch_follows_changed_ids_including_hidden_state_and_masks(self):
        net, seqs, blocks = fixture()
        cache = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        layout = Layout(cache, cache, LIBRARY)
        layout.columns = torch.arange(320)
        cache.apos = torch.arange(64)
        ids = torch.empty(len(blocks), dtype=torch.int64)
        batch = Batch(layout, ids, (144, 48, 160, 64))
        for group in (blocks, blocks[::-1]):
            ids.copy_(torch.tensor([cache.index[id(s), k] for s, k in group]))
            inputs, *dense = cache.gather(group, 16, False)
            packed, *rest = batch.gather(group, 16, False)
            torch.testing.assert_close(dense, rest)
            a = net(*inputs, dense[0], dense[2], compute_belief=False)
            b = batch.forward(net, *packed, rest[0], rest[2])
            self.assertTrue(torch.isneginf(b[0][:, a[0].size(1):]).all())
            torch.testing.assert_close(a[0], b[0][:, :a[0].size(1)], rtol=2e-5, atol=2e-6)
            torch.testing.assert_close(a[1:], b[1:], rtol=2e-5, atol=2e-6)

    @unittest.skipUnless(LIBRARY, 'Set TRACE7_UNION_LIBRARY to the E627 build')
    def test_reject_illegal_link_and_multiple_prior_markers(self):
        p, a, info, indices = sample()
        p[1:3, 1] = 22
        with self.assertRaisesRegex(ValueError, 'layout'):
            build(p, a, info, indices, LIBRARY)
        p[1:3, 1] = 11
        a[1, 2] = 32767
        with self.assertRaisesRegex(ValueError, 'layout'):
            build(p, a, info, indices, LIBRARY)


if __name__ == '__main__':
    unittest.main()
