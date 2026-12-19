"""E359 CPU reference and graph checks. The CUDA proof is opt-in in link_reduce.py."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
import link_reduce as links
from model import Policy


class LinkReduction(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)

    def test_ordered_deliveries_and_signed_gradients(self):
        self.assertEqual(links.prove('cpu'), dict(ordered=8, fallback=4))

    def test_group_limit_is_per_channel_and_includes_null_self(self):
        counts = Counter()
        x = torch.ones(2, 64, 48)
        index = torch.zeros(2, 64, 2, dtype=torch.long)
        index[:, 1:31] = 1
        self.assertEqual(links.route(x, index, counts)[0, 0, 0].item(), 60)
        index[1, 31, 0] = 1
        self.assertEqual(links.route(x, index, counts)[1, 0, 0].item(), 61)
        index[1, 0, 0] = 4  # no longer a null self-send to slot one
        self.assertEqual(links.route(x, index, counts)[1, 3, 0].item(), 1)
        self.assertEqual(counts, dict(ordered=2, fallback=1))

    def test_reject_malformed_and_nonfinite(self):
        x = torch.ones(2, 5, 48)
        index = torch.zeros(2, 5, 2, dtype=torch.int32)
        for y, ix in ((x[..., :32], index), (x.double(), index), (x, index.float()),
                      (x, index[:1]), (x, index[..., 0]), (x[:, :0], index[:, :0]),
                      (x.repeat(1, 52, 1), index.repeat(1, 52, 1)), (x*float('nan'), index)):
            with self.assertRaises(ValueError):
                links.route(y, ix)
        for dest in (-1, 6, 2**32+1):
            ix = index.long()
            ix[0, -1, 1] = dest
            with self.assertRaisesRegex(ValueError, 'Invalid local link'):
                links.route(x, ix)
        out = links.route(x.requires_grad_(), index)
        with self.assertRaisesRegex(ValueError, 'Nonfinite'):
            out.backward(torch.full_like(out, float('inf')))

    def test_two_pass_members_adam_and_all_gradients(self):
        # Surround the isolated operation with the unchanged learned projections.
        for amp in (False, True):
            with self.subTest(bf16=amp), torch.random.fork_rng(devices=[]):
                torch.manual_seed(359)
                net = nn.Module()
                net.send = nn.Sequential(nn.Linear(192, 48), nn.GELU())
                net.receive = nn.Linear(48, 192, bias=False)
                net.local_norm = nn.LayerNorm(192)
                pair = [net, deepcopy(net)]
                optimizers = [torch.optim.AdamW(m.parameters(), lr=3e-6) for m in pair]
                for step in range(2):
                    x = torch.randn(6, 44, 192)
                    board = torch.zeros(6, 44, 32, dtype=torch.int32)
                    board[:, :29, 20:22] = torch.randint(0, 9, (6, 29, 2))
                    board[0] = 0
                    board[-1] = board[-2]
                    grad = torch.randn_like(x)
                    rows = []
                    for j, (m, opt) in enumerate(zip(pair, optimizers)):
                        opt.zero_grad(set_to_none=True)
                        pieces = x.clone().requires_grad_()
                        with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                            if j:
                                inbox = links.route(m.send(pieces), board[..., 20:22])
                                output = m.local_norm(pieces + m.receive(inbox))
                            else:
                                output = Policy._members(m, pieces, board)
                        output.backward(grad)
                        opt.step()
                        rows.append([output, pieces.grad, *[p.grad for p in m.parameters()],
                                     *m.parameters(), *[v for p in m.parameters() for v in opt.state[p].values()]])
                    for i, (orig, candidate) in enumerate(zip(*rows, strict=True)):
                        links._same(orig.reshape(-1), candidate.reshape(-1), f'step {step}, tensor {i}')


if __name__ == '__main__':
    unittest.main()
