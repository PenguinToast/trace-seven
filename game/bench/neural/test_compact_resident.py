"""CPU parity of board compaction for grouped PPO, including backward."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from compact_resident import CompactResident, compare, stage
from encoder_graph import Batch
from encoder_pack import Layout
from resident import Resident
from test_encoder_pack import fixture, LIBRARY


class CompactResidentTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        net, seqs, self.blocks = fixture()
        self.net = net
        for seat, s in enumerate(seqs):
            for i, (_, _, memory) in enumerate(s.behavior):
                memory.fill(seat + i / 100.)
        self.host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)

    def test_preserve_first_row_without_permitting_dense_access(self):
        host = self.host
        # A nonmonotone address sequence with two copies of one piece.
        indices = torch.tensor([[0, 0], [7, 1], [3, 2], [7, 4]], dtype=torch.int32)
        meta = host.info.clone()
        cache = CompactResident(host, indices, 'cpu')
        self.assertTrue(torch.equal(cache.board[:4], host.board[[0, 7, 3, 7]]))
        self.assertTrue(torch.equal(indices[:, 0], torch.arange(4)))
        self.assertTrue(torch.equal(indices[:, 1], torch.tensor([0, 1, 2, 4])))
        self.assertTrue(torch.equal(cache.board[cache.info[:, 0]], host.board[meta[:, 0]]))
        self.assertTrue(torch.equal(meta[:, 1:], cache.info[:, 1:]))
        self.assertTrue(torch.equal(meta, host.info))
        with self.assertRaisesRegex(ValueError, 'first board row'):
            cache.gather(self.blocks, 16, False)

    @unittest.skipUnless(LIBRARY, 'Set TRACE7_UNION_LIBRARY to the E627 build')
    def test_gathers_recurrent_state_and_all_gradients_match_exactly(self):
        original = Layout(self.host, self.host, LIBRARY)
        compact = stage(self.host, 'cpu', LIBRARY)
        self.assertLess(compact.cache.board.nbytes, self.host.board.nbytes)
        self.assertEqual(len(compact.cache.board), 1 + compact.counts[0] + len(self.host.info))
        for layout in (original, compact):
            layout.columns = torch.arange(320)
            layout.cache.apos = torch.arange(64)
        ids = torch.empty(len(self.blocks), dtype=torch.long)
        net = self.net

        def derivatives(batch, group):
            inputs, hidden, _, chosen, *_ = batch.gather(group, 16, False)
            hidden.requires_grad_()
            outputs = batch.forward(net, *inputs, hidden, chosen)
            loss = sum(y.masked_fill(y.isneginf(), 0.).square().mean() for y in outputs if y is not None)
            return outputs, torch.autograd.grad(loss, (hidden, *net.parameters()), allow_unused=True)

        left, right = (Batch(layout, ids, (144, 48, 160, 64)) for layout in (original, compact))
        for group in (self.blocks, self.blocks[::-1]):
            compare(original, compact, group)
            ids.copy_(torch.tensor([self.host.index[id(s), i] for s, i in group]))
            a, ga = derivatives(left, group)
            b, gb = derivatives(right, group)
            self.assertGreater(ga[0].abs().max().item(), 0.)
            torch.testing.assert_close((a, ga), (b, gb), rtol=0., atol=0., check_stride=True)


if __name__ == '__main__':
    unittest.main()
