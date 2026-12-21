from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_graph


class ProjectionRoute(unittest.TestCase):
    def test_equal_isolated_rows_and_rebased_links_across_deals(self):
        board = torch.zeros((2, 4, 32), dtype=torch.int32)
        board[:, :3, 1] = 1
        board[:, 0, 0] = 19
        board[:, 1, 20:22] = 3
        board[1, 2, 0] = 20
        inverse = torch.tensor([0, 1, 2, 6, 0, 3, 4, 6])
        packed = torch.zeros((1, 7, 32), dtype=torch.int32)
        packed[0, :3] = board[0, :3]
        packed[0, 3:5] = board[1, 1:3]
        packed[0, 3, 20:22] = 5
        restore, plan = actor_graph.route(board, packed, inverse)
        out, back = actor_graph.gather(board, restore, plan)
        self.assertTrue(torch.equal(out, packed))
        self.assertTrue(torch.equal(back, inverse))
        self.assertTrue(torch.equal(out[0, back, 0], board[:, :, 0].flatten()))
        self.assertTrue((board[:, 1, 20:22] == 3).all())

    def test_inference_rebuilds_catalog_and_preserves_actor_buffers(self):
        # Include a padded actor slot and two observations of the same card.
        spec = dict(version=2, cardIds=['fixture'], dimensions=dict(state=48, board=32, actions=36))
        with torch.random.fork_rng(devices=[]), patch.object(
                actor_graph.model, 'card_features', return_value=torch.ones(2, 8)):
            torch.random.default_generator.manual_seed(1087)
            net = actor_graph.model.Policy(spec, width=32, depth=3).eval().requires_grad_(False)
        state = torch.zeros(3, 48, dtype=torch.int32)
        board = torch.zeros(3, 4, 32, dtype=torch.int32)
        actions = torch.zeros(3, 3, 36, dtype=torch.int32)
        state[1, 0] = 1
        board[:2, 0, :2] = 1
        actions[:2, :2, 1] = torch.tensor([1, 2])
        inputs = actor_graph.observation(2, (state, board, actions))
        hidden = actor_graph.memory(2, 3, net.width, 123)
        self.assertFalse(hidden[2].any())
        self.assertFalse(actions[2].any())
        self.assertEqual(inputs[2][2, 0, 1], 1)
        restore = torch.tensor([0, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1])
        layout = actor_graph.gather(board, *actor_graph.route(board, board[:1, :2], restore))
        reads = []
        with torch.inference_mode(), net.text.register_forward_hook(lambda *args: reads.append(1)):
            dense = actor_graph.forward(net, (*inputs, hidden))
            packed = actor_graph.forward(net, (*inputs, hidden), layout)
            self.assertIsNone(net._catalog)
            self.assertEqual(len(reads), 2)
            self.assertFalse(net.history.training)
            self.assertEqual(packed[2].shape, board.shape[:2])
            self.assertEqual(actor_graph.compare((dense, packed), inputs[2], 2)['changed_top'], 0)
            for x, y in zip(dense, packed, strict=True):
                torch.testing.assert_close(x, y)
            with self.assertRaisesRegex(ValueError, 'Overlapping'):
                actor_graph.compare((dense, dense), inputs[2], 2)
            # The probe never relaxes policy restrictions for other callers.
            with self.assertRaisesRegex(ValueError, 'Board reuse'):
                net(*inputs, hidden, board_layout=layout)

    def test_never_read_live_piece_for_padding(self):
        board = torch.zeros((1, 2, 32), dtype=torch.int32)
        board[0, 0, 1] = 1
        with self.assertRaisesRegex(ValueError, 'padding address'):
            actor_graph.route(board, board, torch.tensor([0, 0]))


if __name__ == '__main__':
    unittest.main()
