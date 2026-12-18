"""Exact module boundaries, repeated optimizer steps and mixed eager tails."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import partial_graph as pg
from model import Policy
from test_belief_loss import SPEC, seat


class GraphRouting(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        torch.manual_seed(118)
        self.net = Policy(SPEC, width=64, depth=3, mechanics=True)
        self.net.configure_indexing('padding')

    def test_exact_menu_ranking_stable_on_ties_and_pins_never_refit(self):
        sequences = [SimpleNamespace(rows=[(19, n)]) for n in (5, 2, 3, 5, 3)]
        args = SimpleNamespace(batch=2, length=2, epochs=2, bucket=True, seed=17)
        fit = pg.menu_plan(sequences, args, 1)
        self.assertEqual((fit['widths'], fit['readout_hits'], fit['readout_slots']), ([3], 4, 24))
        fixed = pg.menu_plan(sequences, args, 2, widths=[4, 2])
        self.assertEqual((fixed['widths'], fixed['selected'], fixed['readout_hits']), ([4, 2], [2], 2))
        with self.assertRaises(ValueError):
            pg.menu_plan(sequences, args, 2, widths=[2, 2])
        args.batch = 12
        with self.assertRaises(ValueError):
            pg.menu_plan(sequences, args, 2)

    def exercise(self, device):
        candidate = self.net.to(device)
        ref = deepcopy(candidate)
        models = (ref, candidate)
        optimizers = [torch.optim.AdamW(net.parameters(), lr=.003) for net in models]
        schedule = [(8, 3), (8, 5), (8, 7), (4, 3), (8, 3), (8, 5)]
        plan = dict(full=8, selected=[3, 5], updates=6, tails=1, readout_hits=4, readout_slots=128)
        ids = [id(p) for p in candidate.parameters()]
        with pg.routing(candidate, 'both', plan) as stats:
            self.assertEqual(ids, [id(p) for p in candidate.parameters()])
            for step, (n, width) in enumerate(schedule):
                source = torch.randn(n, 8, 64, device=device)
                menu = torch.randn(n, width, 64, device=device)
                results = []
                for net, opt in zip(models, optimizers):
                    z = source.detach().clone().requires_grad_()
                    moves = menu.detach().clone().requires_grad_()
                    with torch.autocast(device, dtype=torch.bfloat16, enabled=device == 'cuda'):
                        latent = net.blocks[1](z)
                        out = net.readout(moves, latent, readout_index=None)
                    opt.zero_grad(set_to_none=True)
                    # Change the cotangent on every invocation. Both readout
                    # widths must use fresh inputs and current parameters.
                    ((step + 1) * out.square().mean() + latent.square().mean()).backward()
                    grads = [p.grad.detach().clone() for p in net.parameters() if p.grad is not None]
                    opt.step()
                    results.append((out.detach().clone(), z.grad, moves.grad, grads))
                torch.testing.assert_close(*results, atol=0, rtol=0)
                torch.testing.assert_close(ref.state_dict(), candidate.state_dict(), atol=0, rtol=0)
                torch.testing.assert_close(optimizers[0].state_dict(), optimizers[1].state_dict(), atol=0, rtol=0)
        self.assertEqual(stats['middle']['hits'], 5)
        self.assertEqual(stats['readout']['misses'], 1)
        self.assertEqual(stats['readout']['tails'], 1)
        self.assertEqual(stats['readout']['captures'], 2 if device == 'cuda' else 0)
        self.assertNotIn('forward', vars(candidate.blocks[1]))
        self.assertNotIn('forward', vars(candidate.readout))

    def test_mix_of_exact_widths_unseen_width_and_eager_tail(self):
        with patch.object(torch.cuda, 'make_graphed_callables') as capture:
            self.exercise('cpu')
            capture.assert_not_called()

    @unittest.skipUnless(torch.cuda.is_available() and torch.cuda.is_bf16_supported(), 'requires BF16 CUDA')
    def test_actual_graph_backward_reuses_each_shape_with_updated_weights(self):
        self.exercise('cuda')

    def test_reject_packed_readout_and_restore_on_error(self):
        with self.assertRaisesRegex(ValueError, 'dense'):
            with pg.routing(self.net, 'both', dict(full=2, selected=[3])):
                self.net.readout(torch.randn(2, 3, 64), torch.randn(2, 8, 64),
                                 readout_index=torch.arange(3))
        self.assertNotIn('forward', vars(self.net.blocks[1]))
        self.assertNotIn('forward', vars(self.net.readout))

    def test_real_two_pass_control_and_gate_for_final_state_drift(self):
        net = Policy(SPEC, width=16, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters(), lr=.002)
        args = SimpleNamespace(batch=6, length=3, seed=17, bucket=True, belief_mode='none',
                               entropy=.003, kl_penalty=.2, bf16=False, epochs=2, profile=True)
        data = (net, opt, [seat(0, False), seat(1, False)], args)
        with patch.object(pg, 'emit') as emit:
            pg.benchmark(data, repeat=1)
        records = [call.kwargs for call in emit.call_args_list if 'trial' in call.kwargs]
        self.assertEqual(len(records), 8)
        self.assertEqual(len({record['state_sha256'] for record in records}), 1)
        self.assertTrue(all(record['exact'] for record in records))
        self.assertFalse(opt.state)
        self.assertEqual(net._index_mode, 'dense')
        clean = {k: v for k, v in records[0].items() if k.endswith('_sha256') or k == 'metrics'}
        for key in clean:
            reports = [clean, dict(clean, **{key: 'corrupt'})]
            with patch.object(pg, 'timed', side_effect=reports), patch.object(pg, 'emit'):
                with self.assertRaisesRegex(RuntimeError, 'Graph changed'):
                    pg.benchmark(data, repeat=1)
            self.assertEqual(net._index_mode, 'dense')


if __name__ == '__main__':
    unittest.main()
