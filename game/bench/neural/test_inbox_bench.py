"""PPO message routing, including masked self-sends and repeated destinations."""
from contextlib import nullcontext
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import inbox_bench as bench
from learning import update
from resident import Resident
from test_belief_loss import learner, SPEC
from test_link_bounds import records


class InboxTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        torch.set_num_threads(1)

    def test_ragged_sources_include_receiver_zeroes_with_distinct_padding(self):
        board = np.zeros((16, 32), np.int16)
        info = np.array([[1, 7], [8, 6], [14, 2]])
        indices = np.array([[0, 1], [2, 2]])
        board[1:8, 20] = [3, 3, 0, 0, 3, 5, 0]
        board[1:8, 21] = [0, 0, 3, 0, 3, 5, 0]
        board[8:14, 20] = [0, 0, 5, 0, 0, 0]
        plan = bench.Layout(board, info, indices)
        batch = plan.batch([1, 0], 7, 'cpu')
        host, server = batch.sources
        self.assertEqual(host[2].tolist(), [0, 1, 2, 4, 5])
        self.assertEqual(server[2].tolist(), [2, 4, 5])
        # Both retained slots on this shorter board were in the padding suffix.
        self.assertEqual(host[3].tolist(), [2, 4, 0, 3, 1])
        self.assertEqual(host[:2].tolist(), [list(range(5))]*2)
        empty = plan.batch([1], 2, 'cpu')
        self.assertEqual([a.tolist() for a in empty.sources], [[[0], [0]]]*2)
        with self.assertRaisesRegex(ValueError, 'width'):
            plan.batch([1], 7, 'cpu')
        for bad in (-1, 3):
            board[14, 21] = bad  # 3 would fit the allocated board but not the real one.
            with self.assertRaisesRegex(ValueError, 'outside'):
                bench.Layout(board, info, indices)

    def test_dense_derivative_including_collision_and_empty_instances(self):
        # Noncontiguous board view, two channels sending to one slot, and
        # receiver's own null message between real messages in source order.
        rng = np.random.default_rng(37)
        n, b = 32, 130
        raw = np.zeros((n, b+1, 32), np.int32)
        links = raw[:, :b, 20:22]
        links[:, :4, :] = np.array([[3, 3], [3, 0], [0, 0], [3, 3]])
        links[:, 4:18] = rng.integers(0, 9, size=(n, 14, 2))
        links[0] = 0
        table = np.vstack((np.zeros((1, 32), np.int16), raw[:, :b].reshape(-1, 32)))
        info = np.stack([np.arange(n)*b + 1, np.full(n, b)], axis=1)
        batch = bench.Layout(table, info, np.arange(n)[None]).batch([0], b, 'cpu')
        self.assertTrue(all(a.size(1) < b for a in batch.sources))
        links = torch.from_numpy(links)
        for dtype in (torch.float32, torch.bfloat16):
            messages = torch.randn(n, b, 48, dtype=dtype, requires_grad=True)
            grad = torch.randn_like(messages)
            origin = torch.arange(b)
            full = torch.zeros_like(messages)
            for dest in links.unbind(-1):
                index = torch.where(dest > 0, dest - 1, origin)
                sent = messages * (dest > 0).unsqueeze(-1)
                full.scatter_add_(1, index.unsqueeze(-1).expand_as(sent), sent)
            packed = bench.Inbox.apply(messages, links, *batch.sources)
            self.assertTrue(torch.equal(packed, full))
            dense_grad, = torch.autograd.grad(full, messages, grad)
            packed_grad, = torch.autograd.grad(packed, messages, grad)
            self.assertTrue(torch.equal(packed_grad, dense_grad))
            self.assertTrue(torch.equal(packed_grad[0], torch.zeros_like(packed_grad[0])))

    def test_both_passes_preserve_projections_gradients_and_adam(self):
        seqs, blocks = records()
        net, opt = learner()
        net.configure_indexing('padding')
        for empty in (False, True):
            if empty:
                for seq in seqs:
                    for row in seq.rows:
                        row[52:180].reshape(4, 32)[:, 20:22] = 0
            for compact in (False, True):
                model, optimizer = deepcopy((net, opt))
                seen = []
                for name in ('send', 'receive'):
                    def inspect(module, inputs, output, name=name):
                        seen.append((name, inputs[0].shape, output.shape))
                    getattr(model, name).register_forward_hook(inspect)
                with (bench.compact(model) if compact else nullcontext()):
                    resident = Resident(seqs, SPEC, 3, 'cpu', beliefs=False, bound_links=compact)
                    stats = []
                    for order in (blocks, blocks[::-1]):
                        stats.append(update(model, optimizer, order, 3, True, False, beliefs=False, resident=resident))
                        stats.append({k: p.grad.clone() for k, p in model.named_parameters() if p.grad is not None})
                self.assertEqual(seen, [('send', (12, 4, 16), (12, 4, 4)),
                                        ('receive', (12, 4, 4), (12, 4, 16))]*2)
                self.assertEqual(stats[-1]['send.0.weight'].abs().sum() == 0, empty)
                state = stats, model.state_dict(), optimizer.state_dict()
                if compact:
                    torch.testing.assert_close(state, expected, rtol=0, atol=0)
                else:
                    expected = state

    def test_replay_compares_hashes_even_when_arms_alternate(self):
        net, opt = learner()
        seqs, _ = records()
        config = SimpleNamespace(length=3, batch=12, entropy=.003, kl_penalty=.2, belief_mode='none',
                                 device='cpu', seed=17, epochs=2, profile=True, bucket=True)
        opts = SimpleNamespace(repeat=1, no_prefill=False)
        output = []
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        original = net._members, Resident.link_bounds
        with (patch.object(bench, 'capture', return_value=(net, opt, seqs, config)),
              patch.object(bench, 'emit', side_effect=lambda **x: output.append(x))):
            bench.benchmark(opts)
        self.assertEqual((net._members, Resident.link_bounds), original)
        self.assertEqual(net._index_mode, 'dense')
        self.assertEqual([s['arm'] for s in output[:-1]], ['padding', 'inbox', 'inbox', 'padding'])
        self.assertTrue(all(s['hashes'] == output[0]['hashes'] and s['exact'] for s in output[:-1]))
        self.assertEqual(output[1]['dense_link_elements'], 12 * 4 * 4 * 2 * 2)
        self.assertEqual(output[1]['selector_bytes'], output[1]['link_elements'] // 4 * 2)

        # The old flattened GPU experiment failed without recording which
        # component changed. Retain the evidence, but never emit a speedup.
        output.clear()
        original_trial = bench.trial

        def drift(*args, **kwargs):
            stats, values = original_trial(*args, **kwargs)
            if stats['arm'] == 'inbox':
                values[2][0] += 1
            return stats, values

        with (patch.object(bench, 'capture', return_value=(net, opt, seqs, config)),
              patch.object(bench, 'trial', side_effect=drift),
              patch.object(bench, 'emit', side_effect=lambda **x: output.append(x)),
              self.assertRaisesRegex(RuntimeError, 'FP32 probe')):
            bench.benchmark(opts)
        self.assertEqual([row['exact'] for row in output], [True, False])
        self.assertGreater(output[-1]['max_abs_delta']['probe'], 0)
        self.assertEqual((net._members, Resident.link_bounds), original)
        self.assertEqual(net._index_mode, 'dense')


if __name__ == '__main__':
    unittest.main()
