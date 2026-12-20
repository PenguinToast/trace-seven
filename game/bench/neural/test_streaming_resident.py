"""CPU parity, seat boundaries and native lifetime for E807 staging."""
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_resident
from encoder_graph import Batch
from learning import Sequence, credit
from resident import Resident
import streaming_resident as streaming
from test_encoder_pack import fixture


ENCODER = Path(os.getenv('TRACE7_UNION_LIBRARY', '.neural/encoder-e627/union_pack.dll'))
NATIVE = unittest.skipUnless(ENCODER.is_file() and streaming.LIBRARY.is_file(),
                             'Build E627 and E807 or set TRACE7_UNION_LIBRARY and TRACE7_COMPACT_STREAM_LIBRARY')


def seats(sources, lengths):
    for seat, n in enumerate(lengths):
        source = sources[seat % len(sources)]
        rows = [source.rows[j % len(source.rows)].copy() for j in range(n)]
        for j, row in enumerate(rows):
            row[3] = source.result if j+1 == n else 0
            row[9] = 1000*seat + j
        behavior = [(-np.log(int(r[1])), .1, np.full(192, seat + j/100., np.float32))
                    for j, r in enumerate(rows)]
        seq = Sequence(rows, source.result, behavior)
        credit(seq, .8, .95)
        yield seq


def reference(seqs, spec):
    return compact_resident.stage(Resident(seqs, spec, 16, 'cpu', beliefs=False), 'cpu', ENCODER)


class StreamingTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        self.net, self.seqs, self.blocks = fixture()
        self.spec = self.net.spec

    def same(self, left, right):
        for a, b in ((left, right), (left.cache, right.cache)):
            self.assertEqual(vars(a).keys(), vars(b).keys())
            for name, x in vars(a).items():
                if name == 'cache':
                    continue
                y = getattr(b, name)
                if name == 'sequences':
                    self.assertIs(x, y)
                elif isinstance(x, np.ndarray):
                    np.testing.assert_array_equal(x, y, strict=True)
                elif torch.is_tensor(x) or name == 'tables':
                    torch.testing.assert_close(x, y, atol=0, rtol=0, check_stride=True)
                else:
                    self.assertEqual(x, y, name)

    @NATIVE
    def test_all_tables_and_seat_transitions_across_partial_and_full_chunks(self):
        lengths = [1, 15, 16, 17, 31, 32, 33, 16*35+1, 1]
        seqs = list(seats(self.seqs, lengths))
        expected = reference(seqs, self.spec)
        following = np.arange(1, sum(lengths)+1)
        following[np.cumsum(lengths)-1] = sum(lengths)
        blocks = [(s, j) for s in seqs for j in range(0, len(s.rows), 16)]
        for width in (1, 15, 16, 17, 32, 256):
            with self.subTest(width=width):
                layout = streaming.stage(seqs, self.spec, 'cpu', chunk_blocks=width)
                self.same(expected, layout)
                np.testing.assert_array_equal(layout.cache.info[:, 5].numpy(), following)
                compact_resident.compare(expected, layout, blocks[::-1])

    @NATIVE
    def test_no_links_or_labels_and_no_aliases_to_original_rows(self):
        for seq in self.seqs:
            for row in seq.rows:
                row[52:52+32*int(row[0])].reshape(-1, 32)[:, 20:22] = 0
        expected = reference(self.seqs, self.spec)
        for seq in self.seqs:
            for row in seq.rows:
                row[-int(row[0]):] = 32767
        layout = streaming.stage(self.seqs, self.spec, 'cpu', chunk_blocks=1)
        for seq in self.seqs:
            for row in seq.rows:
                row.fill(-1)
            seq.returns.fill(-2)
            seq.advantages.fill(-3)
            seq.behavior[0][2].fill(-4)
        self.assertEqual(layout.counts[2], 0)
        self.same(expected, layout)
        compact_resident.compare(expected, layout, self.blocks)

    @NATIVE
    def test_reordered_padded_forward_and_gradients(self):
        ids = torch.empty(len(self.blocks), dtype=torch.long)
        left = reference(self.seqs, self.spec)
        right = streaming.stage(self.seqs, self.spec, 'cpu', chunk_blocks=1)
        for layout in (left, right):
            layout.columns = torch.arange(320)
            layout.cache.apos = torch.arange(64)
        batches = [Batch(layout, ids, (144, 48, 160, 64)) for layout in (left, right)]

        def derivatives(batch, blocks):
            inputs, memory, _, chosen, *_ = batch.gather(blocks, 16, False)
            memory.requires_grad_()
            outputs = batch.forward(self.net, *inputs, memory, chosen)
            loss = sum(x.masked_fill(x.isneginf(), 0.).square().mean() for x in outputs if x is not None)
            return outputs, torch.autograd.grad(loss, (memory, *self.net.parameters()), allow_unused=True)

        for blocks in (self.blocks, self.blocks[::-1]):
            ids.copy_(torch.tensor([left.cache.index[id(s), start] for s, start in blocks]))
            a, b = (derivatives(batch, blocks) for batch in batches)
            self.assertGreater(a[1][0].abs().max().item(), 0.)
            torch.testing.assert_close(a, b, atol=0, rtol=0, check_stride=True)

    def test_reject_incompatible_inputs_before_borrow(self):
        seq = self.seqs[0]
        orig = seq.rows[0]
        with patch.object(streaming, '_bindings') as native:
            for width in (0, 257, True, 1.5):
                with self.assertRaises(ValueError):
                    streaming.stage([seq], self.spec, 'cpu', chunk_blocks=width)
            for bad in ([], [seq, seq], [Sequence([], 1)]):
                with self.assertRaises(ValueError):
                    streaming.stage(bad, self.spec, 'cpu')
            for bad in (orig[:-1], orig[::-1], orig[None], orig.astype('>i2')):
                seq.rows[0] = bad
                with self.assertRaises(ValueError):
                    streaming.stage([seq], self.spec, 'cpu')
            seq.rows[0] = orig
            seq.value_weights = np.ones_like(seq.returns)
            with self.assertRaises(ValueError):
                streaming.stage([seq], self.spec, 'cpu')
            native.assert_not_called()

    def test_native_owner_released_once_even_on_invalid_output(self):
        run, free = Mock(return_value=None), Mock()
        with patch.object(streaming, '_bindings', return_value=(run, free)):
            with self.assertRaisesRegex(ValueError, 'streaming'):
                streaming.stage(self.seqs, self.spec, 'cpu')
            free.assert_not_called()
            run.return_value = 17
            with self.assertRaisesRegex(ValueError, 'table lengths'):
                streaming.stage(self.seqs, self.spec, 'cpu')
            free.assert_called_once_with(17)

    @NATIVE
    def test_invalid_choice_or_link_rejected_even_in_later_chunk(self):
        row = self.seqs[-1].rows[-1]
        for field, invalid in ((2, row[1]), (52 + 20, 32767)):
            original = row[field]
            row[field] = invalid
            with self.assertRaisesRegex(ValueError, 'streaming'):
                streaming.stage(self.seqs, self.spec, 'cpu', chunk_blocks=1)
            row[field] = original


if __name__ == '__main__':
    unittest.main()
