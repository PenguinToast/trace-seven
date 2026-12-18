"""CPU checks for skipping link-free board prefixes during PPO."""
from contextlib import redirect_stderr
from copy import deepcopy
from io import StringIO
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_bench as bench
import resident
from test_belief_loss import learner, seat


def links(row):
    return row[52:180].reshape(4, 32)[:, 20:22]


class PrefixTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_both_channels_both_endpoints_and_repeated_tail(self):
        net, _ = learner()
        seq = seat(0)
        # Default edge slot 3 -> 2. One earlier receiver, one earlier sender.
        links(seq.rows[1])[3, 0] = 2
        links(seq.rows[4])[0, 1] = 4
        with bench.routing(net, bench.PREFIX):
            cache = resident.Resident([seq], net.spec, 2, 'cpu', beliefs=False, bound_links=True)
            for start, expected in ((0, 1), (2, 2), (4, 0)):
                self.assertEqual(cache.link_bounds([(seq, start)], 4)[0], expected)
            self.assertEqual(cache.link_bounds([(seq, 2), (seq, 0)], 4)[0], 1)
            with self.assertRaisesRegex(ValueError, 'dense board width'):
                cache.link_bounds([(seq, 0)], 5)

    def test_collisions_and_empty_sends_preserve_gradients(self):
        for empty in (False, True):
            base, _ = learner()
            base.double()
            net = deepcopy(base)
            seq = seat(1)
            for row in seq.rows:
                edge = links(row)
                edge.fill(0)
                if not empty:
                    # Three contributions to the same inbox, in both channels.
                    edge[2, 0] = 2
                    edge[3] = 2
            with self.subTest(empty=empty), bench.routing(net, bench.PREFIX):
                cache = resident.Resident([seq], net.spec, 2, 'cpu', beliefs=False, bound_links=True)
                blocks = [(seq, 4)]
                (_, board, _), *_ = cache.gather(blocks, 2, False)
                bounds = cache.link_bounds(blocks, 4)
                self.assertEqual(bounds[0], 3 if empty else 1)
                before = board.clone()
                x = torch.randn(2, 4, net.width, dtype=torch.double, requires_grad=True)
                y = x.detach().clone().requires_grad_()
                dense = base._members(x, board, link_bounds=bounds[1])
                actual = net._members(y, board, link_bounds=bounds)
                self.assertTrue(torch.equal(before, board))
                torch.testing.assert_close(actual, dense)
                weights = torch.randn_like(dense)
                dense.backward(weights)
                actual.backward(weights)
                torch.testing.assert_close(y.grad, x.grad)
                for name, param in net.named_parameters():
                    if name.startswith(('send.', 'receive.', 'local_norm.')):
                        self.assertIsNotNone(param.grad, name)
                        torch.testing.assert_close(param.grad, base.get_parameter(name).grad)
                        if not name.startswith('local_norm.'):
                            self.assertEqual(bool(param.grad.any()), not empty)

    def test_rejects_unsupported_layouts_and_restores_hooks_on_error(self):
        net, _ = learner()
        original = resident.link_ranges, resident.Resident.link_bounds
        seq = seat(0)
        links(seq.rows[-1])[3, 0] = 5
        with self.assertRaisesRegex(ValueError, 'outside its observation'), bench.routing(net, bench.PREFIX):
            resident.Resident([seq], net.spec, 2, 'cpu', beliefs=False, bound_links=True)
        self.assertEqual(original, (resident.link_ranges, resident.Resident.link_bounds))
        self.assertNotIn('_members', vars(net))
        board = torch.zeros(1, 4, 32)
        pieces = torch.zeros(1, 4, net.width)
        for kwargs in (dict(prefix=1), dict(offsets=torch.tensor([0])), dict(link_bounds=((0, 1), (0, 1)))):
            with self.assertRaisesRegex(ValueError, 'bounded dense'):
                bench.prefix_members(net, pieces, board, **({'link_bounds': (2, ((0, 1), (3, 4)))} | kwargs))

    def test_two_pass_replay_and_dense_probe(self):
        self.assertNotIn(bench.PREFIX, bench.arguments(['run']).arms)
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            bench.arguments(['run', '--arms', 'prefix-padding'])
        opts = bench.arguments(['run', '--arms', 'links-padding', 'prefix-padding', '--repeat', '1'])
        net, opt = learner()
        for group in opt.param_groups:
            group['lr'] = 3e-6  # Same rate as the native compact Scratch replay.
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True)
        data = (net, opt, [seat(0), seat(1)], args)
        records = []
        with patch.object(bench, 'capture', return_value=data), \
                patch.object(bench, 'emit', side_effect=lambda **kw: records.append(kw)):
            bench.benchmark(opts)
        warm = {r['arm']: r for r in records if r.get('cold') is False}
        cold = {r['arm']: r for r in records if r.get('cold') is True}
        row = warm[bench.PREFIX]
        keys = ('state_sha256', 'parameter_sha256', 'optimizer_sha256', 'probe_sha256')
        for key in keys:
            self.assertEqual(warm['dense'][key], warm['links-padding'][key])
            self.assertEqual(row[key], cold[bench.PREFIX][key])
        # The smaller GEMM can round parameter gradients differently.
        self.assertLess(max(row['max_abs_delta'].values()), 1e-4)
        self.assertEqual(row['exact'], all(row[k] == warm['dense'][k] for k in (*keys, 'metrics')))
        self.assertEqual((row['member_rows_dense'], row['member_rows_skipped']), (96, 48))
        self.assertEqual(row['link_elements'], warm['links-padding']['link_elements'])

    def test_exact_gate_rejects_probe_only_drift(self):
        net, opt = learner()
        opts = bench.arguments(['run', '--arms', 'links-padding', 'prefix-padding',
                                '--repeat', '0', '--require-exact'])

        def trial(*args, **kwargs):
            probe = torch.tensor([1e-8 if '_members' in vars(net) else 0.])
            return dict(state_sha256='same', metrics=[]), (torch.zeros(1), torch.zeros(1), probe)

        with patch.object(bench, 'capture', return_value=(net, opt, [], None)), \
                patch.object(bench, 'trial', trial), patch.object(bench, 'emit') as emit, \
                self.assertRaisesRegex(RuntimeError, 'fixed probe'):
            bench.benchmark(opts)
        self.assertEqual(emit.call_args.kwargs['exact'],
                         {'dense': True, 'links-padding': True, 'prefix-padding': False})


if __name__ == '__main__':
    unittest.main()
