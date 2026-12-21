"""Reuse one fixed slot through changing native tables and both PPO passes."""
from copy import deepcopy
from functools import partial
from math import prod
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from encoder_graph import Batch, CAPACITIES
from ppo_frontier import resident_bytes
import ppo_graph
from ppo_slots import BOUNDS, Slots, schema, sizes
from test_streaming_resident import fixture, seats, streaming


class AllocationTest(unittest.TestCase):
    def test_all_dynamic_tables_accounted(self):
        fields = schema(BOUNDS)
        self.assertEqual(sum(prod(shape)*dtype.itemsize for shape, dtype in fields.values()),
                         resident_bytes(BOUNDS))
        with self.assertRaisesRegex(ValueError, 'bounds'):
            schema((16, 1, 5, 17, 3, 16))


@unittest.skipUnless(streaming.LIBRARY.is_file(), 'Build the E807 compact staging library')
class RefreshTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        cls.net, cls.source, _ = fixture()

    def stage(self, lengths):
        seqs = list(seats(self.source, lengths))
        return streaming.stage(seqs, self.net.spec, 'cpu')

    def test_old_batch_reads_new_tables_and_terminal_masks_in_both_directions(self):
        large, small = self.stage([17, 31, 32]), self.stage([16, 2, 1])
        slot = Slots('cpu', sizes(large))
        pointers = [v.data_ptr() for v in slot.storage.values()]
        ids = torch.arange(64)
        old = [Batch(slot, ids, key) for key in CAPACITIES]
        for current in (large, small, large):
            current.columns = torch.arange(320)
            current.cache.apos = torch.arange(24)
            ids.copy_(torch.arange(63, -1, -1) % len(current.cache.index))
            self.assertTrue(slot.fill(current))
            self.assertEqual(pointers, [v.data_ptr() for v in slot.storage.values()])
            self.assertEqual((slot.cache.info[:len(current.cache.info), 5] == slot.bounds[0]).sum().item(), 3)
            for actual in old:
                expected = Batch(current, ids, actual.shape)
                torch.testing.assert_close(actual.gather(ids, 16, False), expected.gather(ids, 16, False),
                                           rtol=0, atol=0, check_stride=True)
                widths, a = actual.shape[:3], actual.shape[3]
                torch.testing.assert_close(slot.select(ids, a, widths), current.select(ids, a, widths),
                                           rtol=0, atol=0, check_stride=True)

    def test_no_partial_refresh_on_overflow_or_invalid_input(self):
        a, b = self.stage([1, 16]), self.stage([32, 16])
        slot = Slots('cpu', sizes(a))
        self.assertTrue(slot.fill(a))
        old = {k: t.clone() for k, t in slot.storage.items()}
        self.assertFalse(slot.fill(b))
        a.cache.info[0, 5] = len(a.cache.states)
        with self.assertRaisesRegex(ValueError, 'next-state'):
            slot.fill(a)
        a.cache.hidden = a.cache.hidden.half()
        with self.assertRaisesRegex(ValueError, 'hidden'):
            slot.fill(a)
        torch.testing.assert_close(slot.storage, old, rtol=0, atol=0)

    def test_two_pass_ppo_with_short_tail_seat_has_identical_adamw_state(self):
        large, small = self.stage([17, 16]), self.stage([1, 15])
        slot = Slots('cpu', sizes(large))
        a, b = deepcopy(self.net), deepcopy(self.net)
        left, right = [torch.optim.AdamW(net.parameters(), lr=3e-6) for net in (a, b)]
        cfg = SimpleNamespace(length=16, bf16=False, entropy=.005, kl_penalty=0., mechanics_weight=.2)
        indices = torch.tensor(ppo_graph.CHANGES)
        for current in (small, large):
            current.columns = torch.arange(320)
            current.cache.apos = torch.arange(24)
            self.assertTrue(slot.fill(current))
            for reverse in (False, True):
                blocks = [(seq, start) for seq in current.cache.sequences for start in range(0, len(seq.rows), 16)]
                if reverse:
                    blocks.reverse()
                ids = torch.tensor([current.cache.index[id(s), start] for s, start in blocks])
                def step(model, opt, table):
                    batch = Batch(table, ids, CAPACITIES[0])
                    with patch.object(model, 'forward', partial(batch.forward, model)):
                        result = ppo_graph.compute(model, opt, batch, blocks, cfg, indices)
                    ppo_graph.finish(model, opt)
                    return result
                torch.testing.assert_close(step(a, left, current), step(b, right, slot), rtol=0, atol=0)
                torch.testing.assert_close(a.state_dict(), b.state_dict(), rtol=0, atol=0)
                torch.testing.assert_close(left.state_dict(), right.state_dict(), rtol=0, atol=0)


if __name__ == '__main__':
    unittest.main()
