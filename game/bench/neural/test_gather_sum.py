"""CPU checks for the E503 board-only PPO optimization."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalogue_bags
import gather_sum


class BoardSum(unittest.TestCase):
    def test_strided_ids_and_upstream_gradients_in_both_precisions(self):
        self.assertEqual(gather_sum.prove('cpu'),
                         dict(device='cpu', exact=True, cases=6, board=17520, fp32=3, bf16=3))

    def test_ordered_reader_counts_both_reads_but_fuses_only_the_board(self):
        net = SimpleNamespace(linked=True, training=True, width=192, _index_mode='padding',
                              _pack_moves=False, zone=torch.nn.Embedding(32, 192, padding_idx=0))
        original = catalogue_bags.lookup
        # The first row is a hidden card, the second a padding sentinel.
        # Both read design zero but only the real row may contribute to it.
        cards = torch.zeros(2, 192, requires_grad=True)
        cards.data[0, 0] = 2.**32
        net.zone.weight.data[7, 0] = -(2.**32)
        padded = torch.cat((cards, cards[:1].detach().expand(128, -1)))
        board = torch.zeros(1, 2, 32, dtype=torch.int32)
        board[0, 0, 1] = 7
        projections = torch.ones(1, 2, 192, dtype=torch.bfloat16, requires_grad=True)

        def designs(rows):
            return net._catalogue_bags(padded, torch.tensor([[0, 2]]), rows.size(-1))

        with gather_sum.use(net) as coverage, catalogue_bags.catalogue_reads(net) as paired:
            values = net._gather_sum(designs, board, projections)
            menu = net._catalogue_bags(padded, torch.tensor([[1]]), 36)
            self.assertEqual(values[0, 0, 0].item(), 1.)
            (values[0, 0].sum() + 2*values[0, 1].sum() + 3*menu.sum()).backward()
        self.assertEqual(coverage, dict(forward=1, backward=1, board=2, cpu=1, cuda=0))
        self.assertEqual(paired, dict(forward=1, backward=1, board=2, actions=1))
        self.assertTrue(torch.all(cards.grad[0] == 1))
        self.assertTrue(torch.all(cards.grad[1] == 3))
        self.assertTrue(torch.all(net.zone.weight.grad[0] == 0))
        self.assertTrue(torch.all(net.zone.weight.grad[7] == 1))
        self.assertEqual(projections.grad.dtype, torch.bfloat16)
        self.assertTrue(torch.all(projections.grad[0, 1] == 2))
        self.assertIs(catalogue_bags.lookup, original)
        self.assertFalse(hasattr(net, '_gather_sum'))

    def test_dormant_and_interrupted_contexts_restore_the_original_lookup(self):
        net = SimpleNamespace(linked=True, width=192, _index_mode='padding',
                              _pack_moves=False, zone=torch.nn.Embedding(32, 192, padding_idx=0))
        original = catalogue_bags.lookup
        with gather_sum.use(net) as counts:
            # Dense fallback has no ordered catalogue reader.
            x = catalogue_bags.lookup(torch.ones(1, 192), torch.zeros(1, 1, dtype=torch.long))
            self.assertTrue(torch.all(x == 1))
        self.assertEqual(sum(counts.values()), 0)
        with self.assertRaisesRegex(ValueError, 'Missing ordered catalogue'):
            with gather_sum.use(net):
                net._gather_sum(lambda x: x, torch.ones(1, 1, 32), torch.ones(1, 1, 192))
        self.assertIs(catalogue_bags.lookup, original)
        self.assertFalse(hasattr(net, '_gather_sum'))
        with self.assertRaisesRegex(ValueError, 'original E470'):
            gather_sum.inject(b'changed model')

    def test_invalid_card_and_zone_are_rejected_even_for_padding(self):
        cards, zones = torch.ones(3, 192), torch.ones(32, 192)
        projection = torch.ones(1, 1, 192)
        for card, zone in ((-1, 0), (3, 0), (0, -1), (1, 32)):
            with self.subTest(card=card, zone=zone), self.assertRaises((RuntimeError, IndexError)):
                gather_sum.summed(cards, torch.tensor([[card]]), zones,
                                  torch.tensor([[zone]], dtype=torch.int32), projection)
        index = torch.zeros(1, 1, dtype=torch.long)
        for bad in (projection.half(), projection[..., :-1], torch.ones(1, 1, 384)[..., ::2]):
            with self.assertRaises(ValueError):
                gather_sum.summed(cards, index, zones, index.int(), bad)


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
