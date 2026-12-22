"""Keep Hard private and preserve neural memory across shrinking batches."""
from io import BytesIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_hard as panel


def packet(i, side='runner'):
    return dict(i=i, side=side, row='encoded')


def controller(*events):
    data = b''.join(json.dumps(e).encode()+b'\n' for e in events)
    return SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(data))


class HardPanel(unittest.TestCase):
    def test_no_candidate_in_control_or_other_seat(self):
        proc = controller(dict(batch=[packet(0)]))
        with self.assertRaisesRegex(ValueError, 'Wrong policy'):
            panel.collect(proc, [{}], None, 'mirror')
        self.assertEqual(proc.stdin.getvalue(), b'')
        for p in (packet(0, 'corp'), dict(packet(0), truth=123)):
            with self.assertRaisesRegex(ValueError, 'Wrong policy'):
                panel.validate_batch([p], {0}, 'runner')

    def test_finished_games_cannot_reappear(self):
        active = panel.validate_batch([packet(1), packet(2)], {0, 1, 2}, 'runner')
        for indices in ([0], [1, 1], [2, 1], [3]):
            with self.assertRaisesRegex(ValueError, 'Invalid or resumed'):
                panel.validate_batch([packet(i) for i in indices], active, 'runner')

    def test_shrinking_batches_keep_seat_memory(self):
        proc = controller(dict(batch=[packet(0), packet(1)]), dict(batch=[packet(1)]),
                          dict(finished=['one', 'two']))
        net = SimpleNamespace(eval=Mock(), width=1, spec={'cardIds': ['a']})
        states = []

        def act(seats, rows, memory, rng, policies, temperature):
            states.append([memory[k].item() for k in seats])
            return [(i, 0., 0., torch.tensor([i+2.])) for i, _ in seats]

        with patch.object(panel.batch, 'frame') as frame, patch.object(panel.batch, 'lists'), \
                patch.object(panel.batch, 'dispatch', act):
            self.assertEqual(panel.collect(proc, [{}, {}], net, 'runner'), ['one', 'two'])
        self.assertEqual(states, [[0., 0.], [3.]])
        self.assertEqual([c.args[-1] for c in frame.call_args_list], [True, True, False])
        self.assertEqual(proc.stdin.getvalue(), b'[0, 1]\n[1]\n')
