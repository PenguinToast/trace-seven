"""E438 actor routing, ordered link sums and coverage of sampled seat histories."""
from pathlib import Path
import random
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_speed as actor
from model import Policy
from test_actor_compact import frame
from test_belief_loss import SPEC


def linked(game, runner, fan):
    item = frame(game, runner, 40, 7)
    words = np.frombuffer(item['row'], dtype='<i2').copy()
    board = words[52:52+40*32].reshape(40, 32)
    # One null to the receiver itself, plus fan-1 incoming host messages.
    board[1:fan, 20] = 1
    board[2:6, 21] = 1
    return dict(item, row=words.tobytes())


class ActorSpeedTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(438)
            self.net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=1).eval()

    def test_two_channels_ordered_cancellation_and_null_in_both_dtypes(self):
        dest = torch.zeros(2, 9, 2, dtype=torch.int32)
        dest[0, 0:4, 0] = 9
        dest[0, 2:5, 1] = 9
        x = torch.randn(2, 9, 48, generator=torch.Generator().manual_seed(438))
        x[0, :4, 0] = torch.tensor([2.**30, 1., -2.**30, 1.])
        x[0, :4, 1] = torch.tensor([512., 1., 0., 0.])
        for dtype in (torch.float32, torch.bfloat16):
            expected = actor.links.ordinary(x.to(dtype), dest)
            actor.links._same(actor._cpu(x.to(dtype), dest), expected, 'channel boundary')

    def test_guard_includes_null_writer_and_never_routes_invalid_local_addresses(self):
        memory = actor.OrderedForward(self.net, 3)
        memory._pack([linked(0, True, 31)], [1])
        self.assertTrue(memory.ordered)
        memory._pack([linked(0, True, 32)], [1])
        self.assertFalse(memory.ordered)
        for target in (-1, 9, 41):
            item = frame(1, False, 8, 1)
            words = np.frombuffer(item['row'], dtype='<i2').copy()
            words[52+20] = target
            with self.assertRaisesRegex(ValueError, 'Invalid local'):
                memory._pack([linked(0, True, 32), dict(item, row=words.tobytes())], [1, 2])

    def test_shapes_and_seat_histories_across_wide_and_dynamic_fallback(self):
        batches = [[linked(0, True, 31), frame(1, False, 5, 1)],
                   [linked(0, False, 32)], [frame(1, True, 12, 65)],
                   [frame(1, False, 161, 33), linked(0, True, 7)]]
        cpu_rng = torch.get_rng_state()
        py_rng = random.getstate()
        ordinary = actor.Forward(self.net, actor._graphs(self.net), 2, optimized=True)
        fast = actor.OrderedForward(self.net, 2)
        stock = actor.trial(ordinary, batches, 541, 'curve-a-0/0/0', 'stock')
        expected = ordinary._history.clone()
        self.assertEqual(stock['evidence']['dynamic'], 1)
        for memory, mode in [(fast, 'links'), (ordinary, 'no-prefill'), (fast, 'links')]:
            result = actor.trial(memory, batches, 541, 'curve-a-0/0/0', mode)
            self.assertEqual(result['evidence'], stock['evidence'])
            self.assertTrue(torch.equal(memory._history, expected))
            self.assertFalse(self.net.training or '_members' in vars(self.net))
            if mode == 'links':
                self.assertEqual((result['ordered'], result['ordinary']), (4, 2))
        self.assertEqual(random.getstate(), py_rng)
        self.assertTrue(torch.equal(cpu_rng, torch.get_rng_state()))

    def test_census_checks_only_eligible_graph_shapes_and_all_their_padding(self):
        census = actor.Census(self.net, 2, messages=True)
        census._pack([linked(0, True, 31), frame(1, False, 5, 1)], [1, 2])
        census._pack([linked(0, False, 32)], [0])
        census._pack([frame(1, True, 7, 65)], [3])
        stats = census.counts
        self.assertEqual([stats[k] for k in ('ordered', 'wide', 'dynamic', 'peak')], [2, 1, 1, 32])
        self.assertEqual(stats['slots'], 4*160 + 160 + 7)
        self.assertEqual(stats['checked_values'], 4*160*48)

    def test_unsafe_actor_rejected_and_error_leaves_no_hooks_or_prefill_change(self):
        frames = [[linked(0, True, 8)]]
        fast = actor.OrderedForward(self.net, 1)
        with patch.object(actor, '_cpu', side_effect=RuntimeError('failed reduction')):
            with self.assertRaisesRegex(RuntimeError, 'failed reduction'):
                actor.trial(fast, frames, 541, 'curve-a-0/0/0', 'links')
        self.assertNotIn('_members', vars(self.net))
        ordinary = actor.Forward(self.net, actor._graphs(self.net), 1, optimized=True)
        with patch.object(ordinary, 'step', side_effect=RuntimeError('actor interrupted')):
            with self.assertRaisesRegex(RuntimeError, 'actor interrupted'):
                actor.trial(ordinary, frames, 541, 'curve-a-0/0/0', 'no-prefill')
        self.assertTrue(torch.utils.deterministic.fill_uninitialized_memory)
        self.net.train()
        with self.assertRaisesRegex(ValueError, 'Wrong actor'):
            actor.trial(fast, frames, 541, 'curve-a-0/0/0', 'links')


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
