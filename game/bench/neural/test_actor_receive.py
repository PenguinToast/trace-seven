"""E1108. Check a single padded matrix operation on compressed and linked boards."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_receive as probe
from actor_receive import graph
from test_actor_stages import fixture


class Receive(unittest.TestCase):
    @torch.inference_mode()
    def test_only_receive_sees_dense_shape_and_compact_output_is_restored(self):
        net, frame = fixture()
        inputs = (*graph.observation(2, frame), graph.memory(2, 3, net.width, 1084))
        layout = graph.gather(frame[1], *frame[3:])
        candidate = probe.incoming(graph.forward)
        dense = candidate(net, inputs)
        packed = graph.forward(net, inputs, layout)
        observed = []

        def measure(linear, x, batch, slots):
            def inspect(rows):
                observed.append(tuple(rows.shape[:2]))
                self.assertTrue(torch.equal(rows.flatten(0, 1)[:6], x[0]))
                self.assertFalse(rows.flatten(0, 1)[6:].any())
                return linear(rows)
            return original(inspect, x, batch, slots)

        original = probe.projection
        with patch.object(probe, 'projection', measure):
            out = candidate(net, inputs, layout)
        self.assertEqual(observed, [(3, 8)])
        self.assertNotIn('forward', vars(net.receive))
        for expected in (dense, packed):
            check = graph.compare((expected, out), inputs[2], 2)
            self.assertLess(max(check['max_abs']+[check['belief_max_abs']]), 1e-5)

    def test_capacity_guard_and_hook_cleanup(self):
        net, frame = fixture()
        with self.assertRaisesRegex(ValueError, 'capacity'):
            probe.projection(lambda x: x, torch.empty(1, 25, 4), 3, 8)
        with self.assertRaisesRegex(RuntimeError, 'test'):
            def failed(*args):
                raise RuntimeError('test')
            probe.incoming(failed)(net, frame[:3], frame[3:])
        self.assertNotIn('forward', vars(net.receive))
