"""E670. Check alias safety, the optimizer boundary and tail weighting."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gradient_pairs import GradientPairs
from test_encoder_live import recipe, fixture
import encoder_live
from learning import epoch
from native import native_optimizer
from resident import Resident


class PairTest(unittest.TestCase):
    def test_reused_capture_buffers_do_not_overwrite_the_first_gradient(self):
        p, idle = [torch.nn.Parameter(torch.zeros(2)) for _ in range(2)]
        batches = GradientPairs([p, idle], [64, 64, 64, 64, 64, 5])
        buf = torch.empty_like(p)
        output = []
        for i, vector in enumerate([[20, 0], [0, 2], [-8, 4], [8, 0], [1, 7], [3, 4]]):
            # The same graph-owned storage is rebound and overwritten.
            buf.copy_(torch.tensor(vector))
            p.grad = buf
            if batches.ready(i):
                output.append(p.grad.tolist())
            self.assertIsNone(idle.grad)
        self.assertEqual(output, [[10., 1.], [0., 2.], [1., 7.], [3., 4.]])
        self.assertEqual(batches.receipt(), dict(pairs=2, singles=2, optimizer_steps=4, partial=1))

    def test_never_drops_the_first_half_of_an_interrupted_pair(self):
        p = torch.nn.Parameter(torch.ones(2))
        p.grad = torch.ones_like(p)
        batches = GradientPairs([p], [64, 64])
        self.assertFalse(batches.ready(0))
        with self.assertRaises(ValueError):
            batches.receipt()
        p.grad = None
        with self.assertRaises(ValueError):
            batches.ready(1)

    def test_two_pass_tail_and_adam_steps(self):
        self.check_schedule('cpu')

    @unittest.skipUnless(torch.cuda.is_available(), 'Needs CUDA')
    def test_two_pass_graph_reuse_and_eager_tail(self):
        self.check_schedule('cuda')

    def check_schedule(self, device):
        net, seqs, _ = fixture()
        net.to(device)
        args = recipe()
        args.device, args.bf16 = device, device == 'cuda'
        args.pair_gradients = True
        net.configure_indexing('padding')
        # 129 independent one-block histories. Do not reuse block IDs.
        template = next(s for s in seqs if len(s.rows) <= 16)
        data = [deepcopy(template) for _ in range(129)]
        host = Resident(data, net.spec, 16, 'cpu', beliefs=False)
        # The fixture's short menus otherwise take only the eager path.
        # Extend the padding index to the largest captured menu width.
        host.apos = torch.arange(24)
        cache, plan = encoder_live.stage(host, device, args, encoder_live.check(args, net, True))
        opt = native_optimizer(net, args.lr)
        rng = np.random.default_rng(670)
        passes = []
        for i in range(2):
            r = epoch(net, opt, data, args, rng, rl=True, resident=cache, encoder=plan)
            self.assertEqual(r['batches'], 3)
            self.assertEqual(r['pairing'], dict(pairs=1, singles=1, optimizer_steps=2, partial=1))
            self.assertEqual({int(v['step']) for v in opt.state.values()}, {2*(i+1)})
            passes.append(r)
        report = encoder_live.finish(plan, opt, sum(len(s.rows) for s in data),
                                     sum(r[1] > 1 for s in data for r in s.rows), passes)
        if device == 'cuda':
            self.assertEqual((report['eligible'], report['dynamic']), (4, 2))
            self.assertGreater(report['captures'], 0)


if __name__ == '__main__':
    unittest.main()
