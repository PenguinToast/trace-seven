"""Equal 16+16 GRU forwards with a controlled gradient boundary in each history."""
from copy import deepcopy
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit, epoch, update
from resident import Resident
from test_belief_loss import SPEC, learner, seat


def history(side, n=32):
    one = seat(side, labels=False)
    rows, behavior = [], []
    for i in range(n):
        row = one.rows[i % len(one.rows)].copy()
        row[9] = (i + side) % 7
        rows.append(row)
        # The midpoint must be recomputed, never replaced by behavior memory.
        logp, value, _ = one.behavior[i % len(one.rows)]
        h = np.full(16, 50. if i == 16 else .05 * (1 + side), dtype=np.float32)
        behavior.append((logp, value, h))
    seq = Sequence(rows, one.result, behavior)
    credit(seq, .8, .95)
    return seq


def batch():
    seqs = [history(0), history(1)]
    cache = Resident(seqs, SPEC, 32, 'cpu', beliefs=False)
    inputs, hidden, _, answer, *_ = cache.gather([(s, 0) for s in seqs], 32, False)
    return (*inputs, hidden), answer


class MemoryCreditTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_forward_matches_both_ways_through_same_midpoint_and_keeps_seats_separate(self):
        net, _ = learner()
        inputs, answer = batch()
        calls = []

        def watch(_, args, output):
            x, h = args
            calls.append((x.shape, h, output[1]))

        with net.history.register_forward_hook(watch):
            ordinary = net(*inputs, selected=answer)
            self.assertEqual([c[0] for c in calls], [(2, 32, 16)])
            for mode in ('detached', 'connected'):
                calls.clear()
                result = net(*inputs, selected=answer, memory_credit=mode)
                self.assertEqual([c[0] for c in calls], [(2, 16, 16), (2, 16, 16)])
                self.assertTrue(torch.equal(calls[0][2], calls[1][1]))
                self.assertEqual(calls[1][1].requires_grad, mode == 'connected')
                self.assertTrue(torch.equal(result[3], calls[1][2][0]))
                torch.testing.assert_close(result, ordinary)
                if mode == 'detached':
                    reference = result
                else:
                    torch.testing.assert_close(result, reference, rtol=0, atol=0)
        # Changing the first seat's prefix can affect its own next prediction
        # while every output for the other seat stays bit-identical.
        state, *rest = inputs
        changed = state.clone()
        changed[15, 5] += 10
        for mode in ('detached', 'connected'):
            other = net(changed, *rest, selected=answer, memory_credit=mode)
            self.assertNotEqual(other[1][16], reference[1][16])
            for i, (a, b) in enumerate(zip(reference, other, strict=True)):
                start = 1 if i == 3 else 32
                self.assertTrue(torch.equal(a[start:], b[start:]))

    def test_suffix_gradients_cross_only_the_connected_midpoint_in_either_seat(self):
        net, _ = learner()
        inputs, _ = batch()
        for seat_index in (0, 1):
            start = seat_index * 32
            for mode in ('detached', 'connected'):
                projections = []
                with net.state.register_forward_hook(lambda _, args, y: projections.append(y)):
                    _, values, *_ = net(*inputs, memory_credit=mode)
                grad, = torch.autograd.grad(values[start+16], projections[0])
                self.assertGreater(grad[start+16].norm(), 0)
                prefix = grad[start:start+16]
                if mode == 'connected':
                    self.assertGreater(prefix[-1].norm(), 0)
                else:
                    self.assertEqual(prefix.count_nonzero(), 0)
                self.assertEqual(grad[:start].count_nonzero(), 0)
                self.assertEqual(grad[start+17:].count_nonzero(), 0)

    def test_epoch_routes_the_choice_for_host_and_resident_updates_with_masked_tails(self):
        seqs = [history(0, 42), history(1, 19)]
        net, opt = learner()
        args = SimpleNamespace(length=32, batch=96, entropy=.003, kl_penalty=.2, belief_mode='none')
        for cache in (None, Resident(seqs, SPEC, 32, 'cpu', beliefs=False)):
            for mode in ('detached', 'connected'):
                args.memory_credit = mode
                model, optimizer = deepcopy((net, opt))
                report = epoch(model, optimizer, seqs, args, random.Random(4), rl=True, resident=cache)
                self.assertEqual(report['steps'], 61)
                self.assertEqual(report['choices'], sum(int(r[1] > 1) for s in seqs for r in s.rows))
                grad = model.history.weight_ih_l0.grad
                if mode == 'detached':
                    control, old = report, grad
                else:
                    self.assertEqual(report, control)
                    self.assertGreater((grad - old).norm(), 0)

    def test_reject_wrong_shapes_modes_and_evaluation(self):
        net, opt = learner()
        inputs, _ = batch()
        state, board, actions, hidden = inputs
        for bad in [(state[:-1], board[:-1], actions[:-1], hidden), (state, board, actions, hidden[:1]),
                    (state, board, actions, hidden[:, :-1]), (state, board[:-1], actions, hidden),
                    (state, board, actions[:-1], hidden), (state, board, actions[:, :, :-1], hidden),
                    tuple(x[:0] for x in inputs)]:
            with self.assertRaisesRegex(ValueError, '32 steps'):
                net(*bad, memory_credit='detached')
        with self.assertRaises(ValueError):
            net(*inputs, memory_credit='unknown')
        with self.assertRaises(ValueError), torch.no_grad():
            net(*inputs, memory_credit='connected')
        for length, optimizer in ((16, opt), (32, None)):
            with self.assertRaises(ValueError):
                update(net, optimizer, [(history(1), 0)], length, True, False, memory_credit='detached')
        net.eval()
        with self.assertRaises(ValueError):
            net(*inputs, memory_credit='connected')
        with torch.inference_mode():
            self.assertEqual(net(state[:1], board[:1], actions[:1], hidden[:1])[3].shape, (1, 16))
