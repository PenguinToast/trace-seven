"""Staged row bounds must preserve dense PPO, including empty attachment lists."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_bench
from learning import update
from resident import Resident
from test_belief_loss import SPEC, learner
from test_pack_readout import rollout


def records():
    seqs, blocks = rollout()
    # Move two rows to one host in the final short block only. One message
    # also has a server, and its destination is outside the sending range.
    board = seqs[0].rows[-1][52:180].reshape(4, 32)
    board[2:, 20] = 1
    board[3, 21] = 1
    return seqs, blocks


class LinkBoundsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_channel_ranges_depend_on_minibatch_including_repeated_tail(self):
        seqs, blocks = records()
        resident = Resident(seqs, SPEC, 3, 'cpu', beliefs=False, bound_links=True)
        self.assertEqual(resident.link_bounds(blocks[:-1], 4), ((0, 1), (3, 4)))
        self.assertEqual(resident.link_bounds(blocks, 4), ((2, 4), (3, 4)))
        self.assertEqual(resident.link_rows, [9+24, 9+12])
        self.assertEqual(resident.dense_link_rows, (9+12)*4*2)
        with self.assertRaises(ValueError):
            resident.link_bounds(blocks, 3)
        for bad in (-1, 5):
            seqs[1].rows[0][52+21] = bad
            with self.assertRaisesRegex(ValueError, 'outside'):
                Resident(seqs, SPEC, 3, 'cpu', beliefs=False, bound_links=True)

    def test_all_gradients_moments_and_updated_weights_are_exact_with_and_without_links(self):
        seqs, blocks = records()
        for empty in (False, True):
            if empty:
                for seq in seqs:
                    for row in seq.rows:
                        row[52:180].reshape(4, 32)[:, 20:22] = 0
            for mode in ('dense', 'padding'):
                with self.subTest(empty=empty, mode=mode):
                    net, opt = learner()
                    net.configure_indexing(mode)
                    expected = None
                    for bounded in (False, True):
                        model, optimizer = deepcopy((net, opt))
                        resident = Resident(seqs, SPEC, 3, 'cpu', beliefs=False, bound_links=bounded)
                        stats = update(model, optimizer, blocks, 3, True, False, beliefs=False, resident=resident)
                        grads = {k: p.grad for k, p in model.named_parameters()}
                        evidence = (stats, grads, model.state_dict(), optimizer.state_dict())
                        if expected is None:
                            expected = evidence
                        else:
                            torch.testing.assert_close(evidence, expected, rtol=0, atol=0)
                        self.assertIsNotNone(grads['send.0.weight'])
                        self.assertIsNotNone(grads['receive.weight'])
                        self.assertEqual(grads['send.0.weight'].abs().sum() == 0, empty)

    def test_opt_in_two_pass_replay_counts_scatter_elements_on_both_layouts(self):
        opts = index_bench.arguments(['run', '--arms', 'padding', 'links', 'links-padding',
                                      '--repeat', '0', '--require-exact'])
        self.assertNotIn('links', index_bench.arguments(['run']).arms)
        net, opt = learner()
        seqs, _ = records()
        args = SimpleNamespace(length=3, batch=12, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True, bucket=True)
        data = (net, opt, seqs, args)
        results = []
        with patch.object(index_bench, 'capture', return_value=data), \
                patch.object(index_bench, 'emit', side_effect=lambda **kw: results.append(kw)):
            index_bench.benchmark(opts)
        for row in results[:-1]:
            self.assertTrue(row['exact'])
            if row['arm'] in index_bench.LINKS:
                self.assertEqual(row['link_elements'], 2*12*(2+1)*4)
                self.assertEqual(row['dense_link_elements'], 2*12*(4+4)*4)
                layout = index_bench.configure_arm(net, row['arm'])
                checked, _ = index_bench.replay(data, **layout)
                self.assertEqual(checked, (row['state_sha256'], row['metrics']))
            else:
                self.assertNotIn('link_elements', row)
