"""CPU checks of the frozen projection probe."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_slots import MODES, Projected, route, slots, stock, trial, volume
from test_actor_compact import frame
from model import Policy


def full_frame(extra_menu=0, extra_board=0):
    # Both quotas exactly full. Count the sixteenth (dummy) lane's action.
    return [frame(i, i % 2, 108 + extra_board if i == 0 else 102,
                  32 if i == 0 else 17 + extra_menu if i == 1 else 6)
            for i in range(15)]


class ActorSlotsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(272)
        spec = dict(version=2, profile='manual-compact-6-pass', cardIds=['palisade', 'sure_gamble'],
                    dimensions=dict(state=48, board=32, actions=36))
        cls.net = Policy(spec, width=192, depth=3).eval()

    def test_quota_includes_padding_lane_and_overflow_preserves_every_slot(self):
        batch = full_frame()
        self.assertEqual(route(batch, 'both'), ((16, 160, 32), True))
        self.assertFalse(route(full_frame(1), 'readout')[1])
        self.assertFalse(route(full_frame(extra_board=1), 'kv')[1])
        self.assertTrue(route(full_frame(extra_board=1), 'readout')[1])
        self.assertFalse(route(batch[-5:], 'both')[1])
        counts = volume([batch, full_frame(1)], 'both')
        self.assertEqual(counts['readout'], 16*(8+32))
        self.assertEqual(counts['kv'], 16*(104+192))
        # Surplus quota must use distinct padding slots, preserving all
        # legal destinations even when separately linked copies are equal.
        mask = torch.tensor([[1, 0, 0, 1], [1, 1, 0, 1]], dtype=torch.bool)
        index = slots(mask, 3)
        self.assertEqual(len(set(index.tolist())), 6)
        self.assertEqual(mask.flatten()[index].sum(), 5)

    @torch.inference_mode()
    def test_full_logits_value_reordered_seat_histories_and_return_from_dynamic(self):
        dense = full_frame()
        sparse = [frame(i, i % 2, 35, 1 if i else 32, label=42) for i in reversed(range(14))]
        batches = [dense, sparse, full_frame(extra_board=1), [frame(1, False, 56, 65)],
                   full_frame(1), dense]
        for mode in MODES:
            ref, changed = stock(self.net, 15), Projected(self.net, 15, mode)
            for batch in batches:
                x = ref.step(batch, bf16=False)
                y = changed.step(batch, bf16=False)
                for a, b in zip(x[:3], y[:3], strict=True):
                    self.assertTrue(torch.equal(a, b), mode)
                self.assertTrue(torch.equal(ref._history, changed._history))
            self.assertEqual(ref.graphs.fallback, 1)
            self.assertEqual(changed.graphs.fallback, 1)
            ref.graphs.fallback = changed.graphs.fallback = 0
            first, second = trial(ref, batches), trial(changed, batches)
            self.assertEqual(first['digest'], second['digest'])
            self.assertEqual(first['upload_bytes'], second['upload_bytes'])
            self.assertEqual(second['fallback'], 1)

    def test_hooks_restore_the_original_model_on_interruption(self):
        actor = Projected(self.net, 15, 'both')
        block = self.net.blocks[0].kv
        with patch.object(block, 'forward', side_effect=RuntimeError('stop')) as call:
            with self.assertRaisesRegex(RuntimeError, 'stop'):
                actor.step(full_frame(), bf16=False)
            self.assertEqual(call.call_args.args[0].shape, (16*104, 192))
        for layer in (self.net.readout.ff, block, self.net.blocks[2].kv):
            self.assertFalse(layer._forward_pre_hooks or layer._forward_hooks)


if __name__ == '__main__':
    unittest.main()
