"""A captured PPO step must never reuse previous inputs or gradients."""
from copy import deepcopy
from types import SimpleNamespace
import unittest

import torch

from learning import update
from model import CHANGES
from ppo_graph import Replay, Schedule, Static, compute, finish, plan, trial
from resident import Resident
from test_belief_loss import SPEC, learner, seat


class ReplayTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        self.cfg = SimpleNamespace(length=3, entropy=.003, kl_penalty=.2, bf16=False)
        self.one, self.two = seat(0), seat(1)
        self.chunks = [[(self.one, 0), (self.two, 3)], [(self.two, 0)],
                       [(self.two, 3), (self.one, 3)], [(self.two, 0), (self.one, 0)]]
        self.cache = Resident([self.one, self.two], SPEC, 3, 'cpu', beliefs=False)

    def test_smaller_menu_and_tail_clear_previous_batch(self):
        cache = self.cache
        first = cache.gather(self.chunks[0], 3, False)
        buf = Static((6, 8, 8), first)
        self.assertEqual(buf.data[0][0].stride(), (48+8*32+8*36, 1))
        one_move = deepcopy(self.one)
        one_move.rows = one_move.rows[3:4]
        one_move.behavior = one_move.behavior[3:4]
        one_move.advantages = one_move.advantages[3:4]
        one_move.returns = one_move.returns[3:4]
        new = Resident([one_move], SPEC, 3, 'cpu', beliefs=False)
        small = new.gather([(one_move, 0)]*2, 3, False)
        buf.fill(small)
        (_, pieces, moves), *rest = buf.data
        self.assertEqual(torch.count_nonzero(moves[:, 1:]), 0)
        self.assertEqual(torch.count_nonzero(pieces[:, 4:]), 0)
        torch.testing.assert_close(rest, list(small[1:]), atol=0, rtol=0)
        torch.testing.assert_close(moves[:, :1], small[0][2], atol=0, rtol=0)
        with self.assertRaises(ValueError):
            buf.fill(cache.gather(self.chunks[1], 3, False))
        with self.assertRaises(ValueError):
            Static((6, 4, 2), first)

    def test_schedule_consumes_exactly_the_preselected_batches(self):
        s = Schedule(self.cache, self.chunks)
        with self.assertRaises(ValueError):
            s.gather(s.chunks[1], 3, False)
        for c in s.chunks:
            torch.testing.assert_close(s.gather(c, 3, False), self.cache.gather(c, 3, False), atol=0, rtol=0)
        with self.assertRaises(ValueError):
            s.gather(s.chunks[-1], 3, False)

    def test_queued_update_discards_nonfinite_gradients_without_mutating_parent(self):
        net, opt = learner()
        before = deepcopy(net.state_dict())
        self.cache.targets[0, 3] = float('nan')
        with self.assertRaisesRegex(RuntimeError, 'Invalid queued gradient norm'):
            trial(net, opt, self.cache, self.chunks, self.cfg, {}, [None]*len(self.chunks), 'queued')
        self.assertFalse(opt.state)
        torch.testing.assert_close(net.state_dict(), before, rtol=0, atol=0)

    def test_deferred_clip_and_step_match_original_with_tail(self):
        net, opt = learner()
        cfg, cache = self.cfg, self.cache
        catalogue, keys = plan(cache, self.chunks, 6, 1, 1, 1)
        self.assertIsNone(keys[1])
        self.assertEqual(keys[0], keys[3])
        reports = [trial(net, opt, cache, self.chunks, cfg, catalogue, keys, mode)
                   for mode in ('original', 'padded', 'preloaded', 'queued')]
        for report, values in reports[1:]:
            self.assertEqual(reports[0][0]['state'], report['state'])
            torch.testing.assert_close(reports[0][1], values, atol=0, rtol=0)
        with self.assertRaises(ValueError):
            update(net, opt, self.chunks[0], 3, True, False, beliefs=True, backward_only=True)
        self.assertFalse(opt.state)

    @unittest.skipUnless(torch.cuda.is_available(), 'requires a CUDA worker')
    def test_multiple_graphs_eager_fallback_and_changed_weights(self):
        net, _ = learner()
        net.cuda()
        net.history.flatten_parameters()
        opt = torch.optim.AdamW(net.parameters(), lr=.001, fused=True)
        ref, ref_opt = deepcopy((net, opt))
        ref.history.flatten_parameters()
        cache = Resident([self.one, self.two], SPEC, 3, 'cuda', beliefs=False)
        indices = torch.as_tensor(CHANGES, device='cuda')
        first = cache.gather(self.chunks[0], 3, False)
        inputs = [Static(k, first) for k in ((6, 4, 4), (6, 8, 8))]
        graphs = [Replay(net, opt, data, self.chunks[0], self.cfg, indices) for data in inputs]
        self.assertFalse(opt.state)
        for item, use in ((0, 0), (3, 1), (1, None), (2, 0), (3, 0), (0, 1)):
            chunk = self.chunks[item]
            if use is None:
                expected = update(ref, ref_opt, chunk, 3, True, False, .003, .2, resident=cache)
                actual = update(net, opt, chunk, 3, True, False, .003, .2, resident=cache)
            else:
                inputs[use].fill(cache.gather(chunk, 3, False))
                expected = compute(ref, ref_opt, inputs[use], chunk, self.cfg, indices)
                actual = graphs[use].run()
                for a, b in zip(net.parameters(), ref.parameters(), strict=True):
                    torch.testing.assert_close(a.grad, b.grad, rtol=0, atol=0)
                finish(ref, ref_opt)
                finish(net, opt)
            torch.testing.assert_close(expected, actual, rtol=0, atol=0)
            torch.testing.assert_close(ref.state_dict(), net.state_dict(), rtol=0, atol=0)
            torch.testing.assert_close(ref_opt.state_dict(), opt.state_dict(), rtol=0, atol=0)
