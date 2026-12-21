"""E1104. Trace branch alignment separately from CUDA numerical effects."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_stages as probe
from actor_stages import graph


def fixture():
    spec = dict(version=2, cardIds=['fixture'], dimensions=dict(state=48, board=32, actions=36))
    with torch.random.fork_rng(devices=[]), patch.object(
            graph.model, 'card_features', return_value=torch.ones(2, 8)):
        torch.random.default_generator.manual_seed(1104)
        net = graph.model.Policy(spec, width=32, depth=3).eval().requires_grad_(False)
    state = torch.zeros(3, 48, dtype=torch.int32)
    board = torch.zeros(3, 8, 32, dtype=torch.int32)
    actions = torch.zeros(3, 3, 36, dtype=torch.int32)
    board[:2, :3, 1] = 1
    board[:2, 0, 0] = 1
    board[:2, 1, 20:22] = 3
    actions[:2, :2, 1] = torch.tensor([1, 2])
    packed = torch.zeros((1, 6, 32), dtype=torch.int32)
    packed[0, :3] = board[0, :3]
    packed[0, 3:5] = board[1, 1:3]
    packed[0, 3, 20:22] = 5
    inverse = torch.full((3, 8), 5, dtype=torch.int64)
    inverse[:2, :3] = torch.tensor([[0, 1, 2], [0, 3, 4]])
    frame = [state, board, actions, *graph.route(board, packed, inverse.flatten())]
    return net, frame


def capture(net, frame):
    inputs = (*graph.observation(2, frame), graph.memory(2, 3, net.width, 1084))
    tapes = {}
    forward = probe.traced(graph.forward, tapes)
    dense = forward(net, inputs)
    packed = forward(net, inputs, graph.gather(frame[1], *frame[3:]))
    graph.compare((dense, packed), inputs[2], 2)
    return tapes


class Stages(unittest.TestCase):
    @torch.inference_mode()
    def test_merged_rows_links_and_split_kv(self):
        net, frame = fixture()
        for source in (frame, probe.extend(frame)):
            traces = capture(net, source)
            report = probe.stages(traces, source, 2)
            self.assertEqual(report['packed_rows'], len(source[-1]))
            for key, count in [('kv0_board', 6), ('kv2_moves', 4), ('block1', 16)]:
                self.assertEqual(report['stages'][key]['active'], count)
            self.assertLess(max(x['max_abs'] for x in report['stages'].values()), 1e-5)
            self.assertIsNone(net._catalog)
            self.assertFalse(net.piece._forward_hooks)
            traces[True]['mask'][0][0, 0] = False
            with self.assertRaisesRegex(ValueError, 'attention mask'):
                probe.stages(traces, source, 2)

    @torch.inference_mode()
    def test_padding_only_change_cannot_hide_inbox_drift(self):
        net, frame = fixture()
        traces = capture(net, frame)
        # Make this a controlled perturbation irrespective of BLAS rounding.
        for key in ('fields', 'piece', 'sum', 'norm', 'send', 'messages'):
            t = traces[True][key][0]
            traces[False][key][0] = t[0, frame[3].long()].reshape(3, 8, -1)
        traces[True]['piece'][0][0, -1, 0] += 10.
        traces[True]['inbox'][0][0, 0, 3] += 1.
        result = probe.stages(traces, frame, 2)
        self.assertEqual(result['first'], 'inbox')
        self.assertEqual(result['stages']['piece']['changed_padding'], 18)
        self.assertEqual(result['stages']['inbox']['peak'], [0, 0, 3])
        self.assertEqual(result['stages']['inbox']['changed_rows'], 2)


if __name__ == '__main__':
    unittest.main()
