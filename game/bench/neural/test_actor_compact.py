"""CPU checks of the archived actor transfer experiment."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_compact import Compact, Packets, layout, registration, seat, stock, trial
from inference import bucket
from model import Policy


def frame(game, runner, b, a, *, label=-1):
    # Seats intentionally disagree on the first list to catch cross-seat reuse.
    row = np.full(52 + b*33 + a*36, 0, dtype='<i2')
    row[:5] = (b, a, -1, 0, int(runner))
    row[17] = game % 5
    board = row[52:52+b*32].reshape(b, 32)
    board[:2, 0] = (2, 1) if runner else (1, 2)
    board[:2, 1] = (1, 2)
    board[:2, 4] = (1, 3)
    board[2:, 1] = 16
    board[2, 1] = 14
    board[-1, [0, 21, 31]] = (2, 3, -7)
    menu = row[52+b*32:-b].reshape(a, 36)
    menu[:, 1] = 1 + np.arange(a) % 10
    menu[-1, [0, 2, 3, 35]] = (2, 3, b, -5)
    row[-b:] = label
    return dict(i=game, side='runner' if runner else 'corp', row=row.tobytes())


class ActorPacketTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(248)
        spec = dict(version=2, profile='manual-compact-6-pass', cardIds=['palisade', 'sure_gamble'],
                    dimensions=dict(state=48, board=32, actions=36))
        cls.net = Policy(spec, width=16, depth=2).eval()

    def test_exact_padded_shapes_and_no_stale_data_or_labels(self):
        row = frame(3, True, 5, 1)
        key = bucket(2, 5, 1, compact=True)
        packets = Packets(self.net.device, 4, {seat(row): registration(row['row'])}, {key})
        h = torch.full((8, 16), -4.)
        h[7] = 7
        packets.pool[packets.base:].fill_(123)
        packets.host.fill_(456)
        packets.stage([row], key)
        inp, slots = packets.unpack(key, h)
        packets.stage([frame(3, True, 5, 1, label=42)], key)
        changed, _ = packets.unpack(key, h)
        for x, y in zip(inp, changed, strict=True):
            self.assertTrue(torch.equal(x, y))
        state, board, actions, hidden = inp
        self.assertEqual(int(slots[0]), 7)
        self.assertTrue((hidden[0] == 7).all())
        self.assertFalse(hidden[1:].any() or state[1:].any() or board[1:].any())
        self.assertFalse(board[0, 5:].any() or actions[:, 1:].any())
        self.assertTrue((actions[1:, 0, 1] == 1).all())
        self.assertEqual(int(actions[0, 0, 35]), -5)

    def test_mixed_seats_reordered_lanes_dynamic_menu_then_return_to_graph(self):
        batches = [
            [frame(0, True, 8, 4), frame(2, False, 160, 32), frame(3, False, 5, 1)],
            [frame(2, True, 5, 7), frame(0, False, 12, 2)],
            [frame(3, False, 8, 65), frame(2, False, 5, 2)],
            [frame(2, False, 161, 33), frame(0, True, 8, 3)],
            [frame(3, False, 5, 1)],
        ]
        lists = {seat(x): registration(x['row']) for batch in batches for x in batch}
        sizes = {(4, 160, 32), (1, 160, 32), (16, 192, 64)}
        proof = layout(self.net, batches, 4, lists, sizes)
        self.assertEqual((proof['checked'], proof['unchanged_dynamic']), (8, 2))
        baseline = trial(stock(self.net, 4), batches)
        actor = Compact(self.net, 4, lists, sizes)
        for _ in range(2):
            result = trial(actor, batches)
            self.assertEqual(result['digest'], baseline['digest'])
            self.assertEqual(result['fallback'], 1)
            self.assertEqual(result['readback_bytes'], baseline['readback_bytes'])

    def test_reference_mismatch_and_bad_dispatch_rejected_before_gather(self):
        row = frame(1, True, 8, 2)
        key = (4, 160, 32)
        packets = Packets(self.net.device, 2, {3: registration(row['row'])}, {key})
        bad = np.frombuffer(row['row'], dtype='<i2').copy()
        bad[52] = 1
        with self.assertRaisesRegex(ValueError, 'registration'):
            packets.stage([dict(row, row=bad.tobytes())], key)
        for batch in ([row, row], [dict(row, side='corp')], [frame(1, True, 8, 33)],
                      [dict(row, row=row['row'][:-2])], [frame(2, False, 5, 1)]):
            with self.assertRaises(ValueError):
                packets.stage(batch, key)


if __name__ == '__main__':
    unittest.main()
