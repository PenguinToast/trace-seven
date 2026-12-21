"""E1169. Bit and order checks for the inference-only K/V join."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
import routed_kv as trial


def projections(n=64, b=160, a=32):
    # Exercise all 65536 BF16 bit patterns, including payloads of NaNs.
    # Duplicate positions and the last sentinel are distinct legal inputs.
    size = n*b//4
    board = torch.arange(size*384, dtype=torch.int32).short().view(size, 384).view(torch.bfloat16)
    moves = torch.arange(n*a*384, dtype=torch.int32).neg().short().view(n, a, 384).view(torch.bfloat16)
    inverse = torch.arange(n*b, dtype=torch.int32).mul_(17).remainder_(size)
    inverse[::4] = size-1
    inverse[1::4] = 0
    return board, inverse, moves


class RoutedKV(unittest.TestCase):
    @torch.inference_mode()
    def test_reconstructs_every_word_before_and_after_map_change(self):
        for b, a in ((160, 32), (192, 64)):
            board, inverse, moves = projections(b=b, a=a)
            for mapping in (inverse, inverse.flip(0)):
                out = trial.assemble(board, mapping, moves)
                expected = board.index_select(0, mapping).view(64, b, -1)
                self.assertTrue(out.is_contiguous())
                self.assertTrue(torch.equal(out.view(torch.int16),
                                            torch.cat([expected, moves], 1).view(torch.int16)))
                out.zero_()
                self.assertTrue(torch.count_nonzero(board.view(torch.int16)))
                self.assertTrue(torch.count_nonzero(moves.view(torch.int16)))

    def test_rejects_training_and_incompatible_buffers(self):
        board, inverse, moves = projections()
        with self.assertRaises(ValueError):
            trial.assemble(board, inverse, moves)
        with torch.inference_mode():
            raw = torch.zeros(board.numel()+1, dtype=torch.bfloat16)
            for args in [(board.float(), inverse, moves), (board, inverse.long(), moves),
                         (board, inverse[::2], moves), (board, inverse, moves[:, :, :128]),
                         (board[:-1], inverse, moves), (raw[1:].view_as(board), inverse, moves),
                         (board, inverse, moves[0:0]), projections(32), projections(64, 160, 64)]:
                with self.assertRaises(ValueError):
                    trial.assemble(*args)
            for address in (-1, len(board)):
                inverse[0] = address
                with self.assertRaises(RuntimeError):
                    trial.assemble(board, inverse, moves)

    @torch.inference_mode()
    def test_wraps_only_two_reads_and_restores_on_exception(self):
        from types import SimpleNamespace
        blocks = [model.Block(192) for _ in range(3)]
        actor = SimpleNamespace(training=False, width=192, blocks=blocks, _board_reads=(0, 2))

        def visit(net, inputs, layout=None):
            self.assertEqual([i for i, b in enumerate(net.blocks) if 'forward' in vars(b)],
                             [0, 2] if layout else [])
            if layout:
                raise RuntimeError('fail capture')
            return inputs
        call = trial.fused(visit)
        self.assertEqual(call(actor, 'dense'), 'dense')
        with self.assertRaisesRegex(RuntimeError, 'fail capture'):
            call(actor, 'routed', (1, 2))
        self.assertEqual(call(actor, 'recovered'), 'recovered')
        actor.training = True
        with self.assertRaises(ValueError):
            call(actor, 'training', (1, 2))

    @torch.inference_mode()
    def test_block_matches_with_actual_projections_and_mask(self):
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(1169)
            block = model.Block(192).eval()
            latents = torch.randn(64, 8, 192)
            pieces = torch.randn(1, 64*160//4, 192)
            moves = torch.randn(64, 32, 192)
            inverse = projections()[1]
            mask = torch.rand(64, 192) > .4
        mask[:, 0] = True
        args = (block, latents, moves, mask)
        adapted = trial._adapt(model.Block.forward)
        with torch.autocast('cpu', torch.bfloat16, cache_enabled=False):
            for order in (inverse, inverse.flip(0)):
                layout = (pieces, order)
                expected = model.Block.forward(*args, board_kv=layout)
                got = adapted(*args, board_kv=layout)
                self.assertTrue(torch.equal(got.view(torch.int32), expected.view(torch.int32)))


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
