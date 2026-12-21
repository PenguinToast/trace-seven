"""Real packet boundaries, common draw counts and independent recurrent histories."""
from pathlib import Path
import random
import struct
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_recurrent as probe
from actor_recurrent_cpu import Eager, scatter
from test_actor_stages import fixture


def packet(deal, side, *, retired=None):
    terminal = b'' if retired is None else struct.pack('<4I', retired, 0, 3, 0)
    words = np.zeros(52+33*3+36*2, '<i2')
    words[:5] = 3, 2, -1, 0, side
    words[52:52+32*3].reshape(3, 32)[:, 1] = 1
    words[52] = 1
    words[52+32+20:52+32+22] = 3
    words[52+32*3+1:-3:36] = (1, 2)
    words[-3:] = -1
    body = terminal + struct.pack('<II', deal, len(words)) + words.tobytes()
    header = struct.pack('<4I', 0x37545003+31, len(body), 1, int(retired is not None))
    return header, body, np.array([[deal, side, len(terminal)//2+4, 3, 2, len(words), 1, 2]], np.int32)


class Recurrent(unittest.TestCase):
    def test_descriptor_offsets_rebase_once_at_refill_without_mutating_live_rows(self):
        stage = probe.Packets(2, pinned=False)
        stage.stage(*packet(0, 0))
        header, body, rows = packet(1, 1, retired=0)
        host, shape = stage.stage(header, body, rows)
        self.assertEqual(rows[0, 2], 12)
        self.assertEqual(shape, (1, 3, 2))
        source = torch.arange(4, dtype=torch.float32)[:, None]
        layout = scatter(host, shape, (4, 160, 32), source)
        state, board, menu, history = layout.static
        self.assertEqual(layout.index.tolist(), [3])
        self.assertEqual(history[:, 0].tolist(), [3., 0., 0., 0.])
        self.assertEqual(state[:, 0].tolist(), [1, 0, 0, 0])
        self.assertEqual(board[0, 1, 20:22].tolist(), [3, 3])
        self.assertEqual(menu[:, :2, 1].tolist(), [[1, 2], [1, 0], [1, 0], [1, 0]])
        with self.assertRaisesRegex(ValueError, 'refill'):
            stage.stage(*packet(0, 1))

    def test_sampled_action_comparison_consumes_one_draw_per_seat_including_forced(self):
        src = (probe.HERE/'arena.py').read_text(encoding='utf8')
        methods = probe.sampler(src)
        with self.assertRaisesRegex(ValueError, 'sampler'):
            probe.sampler(src.replace('getrandbits(24)', 'getrandbits(23)'))
        player = probe.PairedChoices(1601, 'test', [[0, 0, 1]], methods)
        left = np.array([[0., -np.inf]], dtype=np.float32)
        right = left[:, ::-1]
        for side, length, x, y in [(0, 1, left, left), (1, 2, left, right), (0, 2, right, right)]:
            player.compare(np.array([[0, side, 0, 1, length]]), [x, y])
        result = player.finish()
        self.assertEqual(result['changed'], {'candidate_vs_dense': 1, 'candidate_vs_recorded': 1})
        self.assertEqual(result['first']['candidate_vs_dense'], (0, 'runner', 1, 0, 0, 1))
        reference = random.Random('[1601, "test", 0, "corp"]')
        reference.getrandbits(24)
        reference.getrandbits(24)
        self.assertEqual(player.streams[0, 'corp'].getstate(), reference.getstate())

    @torch.inference_mode()
    def test_carry_separate_arms_through_fallback_and_seat_change(self):
        net, _ = fixture()
        history = [torch.zeros(4, net.width) for _ in range(2)]
        histories = []
        stage = probe.Packets(2, pinned=False)
        for i, side in enumerate([0, 1, 0, 0]):
            host, shape = stage.stage(*packet(0, side))
            key = (1, 8, 3)
            inverse = torch.tensor([0, 1, 2, 3, 3, 3, 3, 3], dtype=torch.int32)
            plan = torch.tensor([[0, 0, 0], [1, 3, 3], [2, 0, 0], [3, 0, 0]], dtype=torch.int32)
            route = None if i == 2 else (key, inverse, plan)
            out = [Eager(net, h, key, r).step(host, shape, r, False)[0]
                   for h, r in zip(history, (None, route), strict=True)]
            self.assertTrue(torch.allclose(*history, atol=1e-5))
            self.assertNotEqual(history[0].data_ptr(), history[1].data_ptr())
            self.assertFalse(history[0][2:].any())
            self.assertTrue(torch.allclose(out[0][0], out[1][0], atol=1e-5))
            histories.append(history[0].clone())
        self.assertTrue(torch.equal(histories[0][0], histories[1][0]))
        self.assertTrue(torch.equal(histories[1][1], histories[-1][1]))
        self.assertFalse(torch.equal(histories[0][0], histories[-1][0]))
