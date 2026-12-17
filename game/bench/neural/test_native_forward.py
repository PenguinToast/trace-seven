"""CPU checks for the two frozen rollout paths, including nonconsecutive seats."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, batch_rows
from native_forward import Forward


SPEC = dict(version=2, profile='manual-compact-7', cardIds=['palisade', 'sure_gamble'],
            dimensions=dict(state=48, board=32, actions=36))


def request(i, side, b, a):
    row = np.zeros(52 + 33 * b + 36 * a, dtype='<i2')
    row[:5] = (b, a, -1, 0, int(side == 'runner'))
    row[9:11] = (i % 7, a - b)
    board = row[52:52 + 32*b].reshape(b, 32)
    board[:, 1] = 16
    board[0, 1] = 14
    board[-1, [0, 21, 31]] = (1, 1, -7)
    moves = row[52 + 32*b:-b].reshape(a, 36)
    moves[:, 1] = 1 + np.arange(a) % 10
    moves[-1, [0, 2, 3, 35]] = (2, 1, b, -5)
    row[-b:] = -1
    return dict(i=i, side=side, row=row.tobytes())


class NativeForwardTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(1729)
        cls.net = Policy(SPEC, width=16, depth=2).eval()

    @torch.inference_mode()
    def test_scores_match_original_loop_over_reordered_seats_and_tails(self):
        # The final seat index exceeds int16. A wider board and menu also
        # exercise the unbucketed fallback without truncating the last link.
        batches = [
            [request(20000, 'runner', 3, 7), request(4, 'corp', 8, 1)],
            [request(4, 'runner', 2, 1)],
            [request(4, 'corp', 6, 3), request(20000, 'runner', 3, 1)],
            [request(4, 'runner', 193, 2), request(7, 'corp', 2, 65)],
            [request(7, 'runner', 2, 1), request(4, 'corp', 3, 2), request(20000, 'corp', 3, 1)],
            [request(20000, 'runner', 3, 7), request(4, 'corp', 8, 1)],
        ]
        dense = Forward(self.net, None, 20001)
        fast = Forward(self.net, None, 20001, optimized=True)
        memory, snapshots = {}, []
        zero = torch.zeros(self.net.width)
        words = seats = 0
        for batch in batches:
            keys = [(x['i'], x['side']) for x in batch]
            inputs = batch_rows([np.frombuffer(x['row'], '<i2') for x in batch], self.net.device, SPEC)
            hidden = torch.stack([memory.get(key, zero) for key in keys])
            logits, value, _, after = self.net(*inputs, hidden=hidden)
            memory.update(zip(keys, after.unbind(), strict=True))
            expected = torch.cat((logits.float(), value[:, None]), 1).numpy()
            words += sum(x.numel() for x in inputs)
            seats += len(keys)
            for forward in (dense, fast):
                got = forward.run(batch)
                self.assertTrue(got.flags.c_contiguous)
                self.assertEqual(got.dtype, np.float32)
                np.testing.assert_array_equal(got, expected)
                self.assertEqual(forward.shape, (len(keys), inputs[1].size(1), inputs[2].size(1)))
            snapshots.append(got)
        self.assertEqual(dense.upload_bytes, 4 * words)
        self.assertEqual(fast.upload_bytes, 2 * words + 8 * seats)
        self.assertGreater(fast.pack_s, 0.)
        self.assertGreater(fast.forward_s, 0.)
        self.assertFalse(np.array_equal(snapshots[0], snapshots[-1]))
        reset = Forward(self.net, None, 20001, optimized=True)
        np.testing.assert_array_equal(reset.run(batches[0]), snapshots[0])

    def test_graph_replay_keeps_only_requested_history_and_no_label_tail(self):
        # A graph owns reusable result buffers. The next call must not
        # overwrite a dormant seat's history or include the old menu rows.
        result = torch.empty(1, self.net.width)
        observed = []

        def replay(state, board, actions, hidden):
            observed.append(hidden.clone())
            result.fill_(len(observed))
            self.assertTrue(torch.is_autocast_enabled('cpu'))
            self.assertEqual(actions[0, -1, 35].item(), -5)
            self.assertEqual(board[0, -1, 31].item(), -7)
            return actions[:, :, 1].float(), hidden[:, 0], None, result

        forward = Forward(self.net, replay, 2, optimized=True)
        first = forward.run([request(1, 'corp', 9, 7)])
        storage = forward._host
        forward.run([request(0, 'runner', 3, 1)])
        forward.run([request(1, 'runner', 3, 1)])
        last = forward.run([request(1, 'corp', 4, 2)])
        self.assertIs(forward._host, storage)
        self.assertEqual([x[0, 0].item() for x in observed], [0, 0, 0, 1])
        np.testing.assert_array_equal(first, [[1, 2, 3, 4, 5, 6, 7, 0]])
        np.testing.assert_array_equal(last, [[1, 2, 1]])

    def test_reject_ambiguous_history_before_any_write(self):
        item = request(1, 'runner', 3, 2)
        for optimized in (False, True):
            forward = Forward(self.net, None, 2, optimized=optimized)
            for bad in ([], [item, item], [dict(item, i=-1)], [dict(item, i=2)]):
                self.assertRaises(ValueError, forward.run, bad)
            self.assertEqual(forward.upload_bytes, 0)


if __name__ == '__main__':
    unittest.main()
