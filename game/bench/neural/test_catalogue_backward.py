"""The reduction can skip padding only if no derivative reaches those rows."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalogue_backward import _Live, _Plan, _Selected, _raw_step, _screen, counts, proof_step
from learning import Sequence, update
from model import Policy
from resident import Resident
from test_belief_loss import SPEC
from test_belief_padding import fixture


class CatalogueTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_two_steps_with_zero_ids_short_tails_and_duplicate_references(self):
        staged, blocks = fixture(192)
        cache = Resident(staged.sequences, SPEC, 3, 'cpu', beliefs=False)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(17)
            net = Policy(SPEC, width=192, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=True)
        candidate, other = deepcopy((net, opt))
        net.configure_indexing('padding')
        for part in (blocks, blocks[::-1]):
            baseline = update(net, opt, part, 3, True, False, bonus=.003, kl_penalty=.2,
                              beliefs=False, resident=cache)
            result, reads = proof_step(candidate, other, cache, part)
            self.assertEqual([(d['allocated'], d['physical'], d['live']) for d in reads],
                             [(72, 56, 42), (180, 36, 31)])
            for d in reads:
                self.assertGreater(d['live_zero'], 0)
                self.assertGreater(d['nonzero_grad_at_zero'], 0)
            torch.testing.assert_close(result, baseline, atol=0, rtol=0)
            torch.testing.assert_close(net.state_dict(), candidate.state_dict(), atol=0, rtol=0)
            torch.testing.assert_close(opt.state_dict(), other.state_dict(), atol=0, rtol=0)
            for a, b in zip(net.parameters(), candidate.parameters(), strict=True):
                torch.testing.assert_close(a.grad, b.grad, atol=0, rtol=0)
            self.assertEqual(candidate._index_mode, 'dense')

    def test_reject_any_nonzero_dropped_gradient(self):
        table = torch.ones(3, 4, requires_grad=True)
        y = _Live.apply(table, torch.tensor([[1, 1, 0]]), torch.tensor([[True, True, False]]), {}, False)
        with self.assertRaisesRegex(ValueError, 'received a gradient'):
            y.sum().backward()
        self.assertIsNone(table.grad)

    def test_segment_and_broadcast_account_for_all_live_zero_derivatives(self):
        staged, blocks = fixture()
        cache = Resident(staged.sequences, SPEC, 3, 'cpu', beliefs=False)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(19)
            net = Policy(SPEC, width=16, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=True)
        initial = deepcopy((net, opt))
        net.configure_indexing('padding')
        ref, raw = _raw_step(net, lambda: update(net, opt, blocks, 3, True, False,
                                                 bonus=.003, kl_penalty=.2, beliefs=False, resident=cache))
        self.assertGreater(float(raw['design.weight'][0].abs().max()), 0.)
        for mode in ('segment', 'split'):
            trial, other = deepcopy(initial)
            (actual, reads), grads = _raw_step(trial, lambda: proof_step(trial, other, cache, blocks, mode))
            self.assertTrue(all(r['live_zero'] > 0 for r in reads))
            summary = _screen((net, opt), (trial, other), ref, actual, raw, grads)
            self.assertEqual(summary['max_abs']['metrics'], 0.)
            self.assertEqual(summary['exact'], not any(summary['max_abs'].values()))
            # A different reduction tree can round differently. The report
            # never declares a sub-tolerance difference an exact match.
            torch.testing.assert_close(raw, grads, rtol=1e-5, atol=1e-6)

    def test_tails_repeat_the_last_physical_row_and_no_other(self):
        s = Sequence([(2, 1, [0, 1], [1]), (1, 2, [0], [0, 0])], 1)
        stats = counts([s], length=3, batch=3)
        self.assertEqual(stats['board']['allocated'], 12)
        self.assertEqual(stats['board']['physical'], 8)
        self.assertEqual(stats['actions']['physical'], 10)
        for row in stats.values():
            self.assertEqual(row['live'], 6)
            self.assertEqual(row['longest_live'], 4)
        self.assertEqual(stats['board']['longest_padded'], 6)
        self.assertEqual(stats['actions']['longest_padded'], 8)

    def test_hardware_plan_stable_zero_partition_and_empty_segments(self):
        staged, blocks = fixture()
        cache = Resident(staged.sequences, SPEC, 3, 'cpu', beliefs=False)
        plan = _Plan(cache, 4)
        ids = [cache.index[id(seq), start] for seq, start in blocks]
        (_, board, actions), _, targets, *_ = cache.gather(blocks, 3, False)
        for value in (None, True, False):
            stats = (Counter(), Counter())
            if value is not None:
                for mask in plan.zero:
                    mask.fill(value)
            layouts = plan.selectors(ids, (6, 15), cache.device, True, stats)
            for table, (shape, pick, named, length, report) in zip((board, actions), layouts, strict=True):
                live = (table[:, :, 1] != 0) & (targets[:, 1:2] != 0)
                key = table[:, :, 0].long() if value is None else torch.full(shape, int(not value))
                a = (live & (key != 0)).flatten().nonzero().flatten()
                b = (live & (key == 0)).flatten().nonzero().flatten()
                self.assertEqual(named, len(a))
                self.assertEqual(0 if length is None else int(length[0]), len(b))
                self.assertTrue(torch.equal(pick, torch.cat((a, b))))
                weights = torch.ones(4, 8, requires_grad=True)
                grad = live[:, :, None].expand(-1, -1, 8).float()
                expected, = torch.autograd.grad(weights[key], weights, grad)
                y = _Selected.apply(weights, key, pick, named, length, report)
                y.backward(grad)
                self.assertTrue(torch.equal(weights.grad, expected))

    def test_refuse_live_zero_kind_or_address_into_padding(self):
        for slot, invalid in ((53, 0), (72, 5), (181, 0), (182, 5)):
            staged, _ = fixture()
            staged.sequences[0].rows[0][slot] = invalid
            cache = Resident(staged.sequences, SPEC, 3, 'cpu', beliefs=False)
            with self.assertRaisesRegex(ValueError, 'Invalid live'):
                _Plan(cache, 4)


if __name__ == '__main__':
    unittest.main()
