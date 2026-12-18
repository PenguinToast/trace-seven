"""Routing proof for repeated targets, entirely empty channels and shuffled short tails."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import edge_scatter as edges
from learning import update
from resident import Resident
from test_belief_loss import learner, SPEC
from test_link_bounds import records


class EdgeTest(unittest.TestCase):
    def test_both_channels_keep_order_across_mixed_widths_and_repeated_tail(self):
        board = np.zeros((7, 32), np.int16)
        info = np.array([[1, 4], [5, 2]])
        indices = np.array([[0, 0], [1, 1]])
        board[1:5, 20] = [4, 4, 2, 0]
        board[[3, 5], 21] = [2, 2]
        plan = edges.Routes(board, info, indices)
        batch = plan.batch([1, 0], 4, 'cpu')
        self.assertEqual(batch.channels[0].tolist(), [[8, 9, 10, 12, 13, 14], [11, 11, 9, 15, 15, 13]])
        self.assertEqual(batch.channels[1].tolist(), [[0, 4, 10, 14], [1, 5, 9, 13]])
        with self.assertRaisesRegex(ValueError, 'width'):
            plan.batch([1], 4, 'cpu')
        for dest in (-1, 3):  # 3 fits padded width but not this physical board
            board[5, 21] = dest
            with self.assertRaisesRegex(ValueError, 'outside'):
                edges.Routes(board, info, indices)

    def test_equal_gradients_and_moments_with_both_links_and_no_links(self):
        seqs, blocks = records()
        for empty in (False, True):
            if empty:
                for seq in seqs:
                    for row in seq.rows:
                        row[52:180].reshape(4, 32)[:, 20:22] = 0
            net, opt = learner()
            net.configure_indexing('padding')
            for sparse in (False, True):
                model, optimizer = deepcopy((net, opt))
                with edges.routing(model, sparse):
                    cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=False, bound_links=sparse)
                    for order in (blocks, blocks[::-1]):
                        stats = update(model, optimizer, order, 3, True, False, beliefs=False, resident=cache)
                    grads = {k: p.grad for k, p in model.named_parameters()}
                    self.assertIsNotNone(grads['send.0.weight'])
                    self.assertEqual(grads['send.0.weight'].abs().sum() == 0, empty)
                    state = stats, grads, model.state_dict(), optimizer.state_dict()
                    if not sparse:
                        baseline = state
                    else:
                        torch.testing.assert_close(state, baseline, rtol=0, atol=0)

    def test_replay_uses_all_edges_in_both_passes_and_restores_hooks(self):
        net, opt = learner()
        seqs, _ = records()
        config = SimpleNamespace(length=3, batch=12, entropy=.003, kl_penalty=.2, belief_mode='none',
                                 device='cpu', seed=17, epochs=2, profile=True, bucket=True)
        opts = SimpleNamespace(repeat=0, no_prefill=False, profile_batches=None)
        output = []
        old = net._members, Resident.link_bounds, torch.are_deterministic_algorithms_enabled()
        warn = torch.is_deterministic_algorithms_warn_only_enabled()
        self.addCleanup(torch.use_deterministic_algorithms, old[-1], warn_only=warn)
        torch.use_deterministic_algorithms(True)
        with (patch.object(edges, 'capture', return_value=(net, opt, seqs, config)),
              patch.object(edges, 'emit', side_effect=lambda **x: output.append(x))):
            edges.benchmark(opts)
        self.assertEqual((net._members, Resident.link_bounds), old[:2])
        self.assertEqual(net._index_mode, 'dense')
        self.assertEqual(output[0]['state_sha256'], output[1]['state_sha256'])
        sparse = output[1]
        self.assertEqual(sparse['dense_link_elements'], 2 * 12 * 4 * 2 * 4)
        # One terminal Corp row with two host links, repeated to fill three steps.
        self.assertEqual(sparse['host_link_rows'], 2 * 2 * 3)
        self.assertEqual(sparse['server_link_rows'], 2 * 12)
        self.assertEqual(sparse['selector_bytes'], 8 * (12 + 24))


if __name__ == '__main__':
    unittest.main()
