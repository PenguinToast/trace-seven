"""Ordinary packed training on synthetic wire frames with changing legal menus."""
from io import BytesIO
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from frame_layout import LayoutDriver, Stager
from model import Policy
from native import Driver, POLICY_MAGIC
from native_forward import Forward
from test_frame_pack import frame
from test_native_forward import SPEC, request


FEATURES = dict(live_ice=True, subroutines=True, captions=True, run_history=True,
                access_links=True, current_links=True)
MAGIC = POLICY_MAGIC + 28 + 3


def reader(wire, *, reference=False, jobs=None, width=2, **kwargs):
    if jobs is None:
        jobs = [dict(index=i, corp='net', runner='net') for i in range(3)]
    args = (SimpleNamespace(stdout=BytesIO(wire), stdin=BytesIO()), jobs, width)
    if reference:
        return Driver(*args, forced_passes=True, shadow=True, defer_hashes=True, **FEATURES, **kwargs)
    return LayoutDriver(*args, **FEATURES, **kwargs)


class FrameLayoutTest(unittest.TestCase):
    @torch.inference_mode()
    def test_visible_change_affects_only_the_acting_seats_private_history(self):
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(1024)
            model = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=16, depth=2).eval()
        histories = []
        for value in (1, 6):
            first = request(0, 'corp', 3, 2)
            row = np.frombuffer(first['row'], dtype='<i2').copy()
            row[9] = value
            first['row'] = row.tobytes()
            steps = [[first, request(1, 'runner', 5, 3)],
                     [request(1, 'corp', 4, 1), request(0, 'runner', 3, 2)],
                     [request(1, 'runner', 5, 1), request(0, 'corp', 6, 5)]]
            d = reader(b''.join(b''.join(frame(rows, magic=MAGIC)) for rows in steps))
            ref = Forward(model, None, 3, optimized=True)
            stager = Stager()
            memory = torch.zeros_like(ref._history)
            for rows in steps:
                expected = ref.run(rows)
                batch = d.receive(0)['batch']
                inputs, index = ref._upload(*stager.stage(batch))
                hidden = memory.index_select(0, index)
                logits, values, _, after = model(*inputs, hidden=hidden)
                memory.index_copy_(0, index, after)
                self.assertTrue(torch.equal(memory, ref._history))
                np.testing.assert_array_equal(torch.cat((logits, values[:, None]), 1).numpy(), expected)
                d.send(0, [0, 0])
            histories.append(memory)
        self.assertFalse(torch.equal(histories[0][0], histories[1][0]))
        self.assertTrue(torch.equal(histories[0][1:], histories[1][1:]))

    def test_refill_and_reverse_seats_preserve_history_rows_and_hashes(self):
        stream = b''.join(b''.join(frame(rows, done=done, magic=MAGIC)) for rows, done in [
            ([request(0, 'corp', 2, 4), request(1, 'runner', 4, 1)], []),
            ([request(1, 'corp', 193, 3), request(0, 'runner', 3, 65)], []),
            ([request(2, 'runner', 5, 2), request(1, 'corp', 3, 8)], [(0, 0, 5, 3)]),
            ([request(2, 'corp', 8, 1)], [(1, 1, 3, 0)]),
            ([], [(2, 2, 3, 1)]),
        ])
        completed = []
        ref = reader(stream, reference=True)
        opt = reader(stream, on_complete=lambda i, trace: completed.append((i, list(trace))))
        model = SimpleNamespace(spec=SPEC, device=torch.device('cpu'), width=3)
        baseline = Forward(model, None, 3, optimized=True)
        stager = Stager()
        for moves in ([2, 0], [0, 48], [1, 7], [0], []):
            original, candidate = ref.receive(0), opt.receive(0)
            self.assertEqual(original['results'], candidate['results'])
            self.assertEqual(ref.pending, opt.pending)
            if not moves:
                self.assertIsNone(candidate['batch'])
                break
            rows, layout = original['batch'], candidate['batch']
            self.assertEqual(layout.seats, [(r['i'], r['side']) for r in rows])
            slots = [2*r['i']+int(r['side'] == 'runner') for r in rows]
            expected, addresses = baseline._pack(rows, slots)
            host, n, b, a = stager.stage(layout)
            self.assertEqual((n, b, a), (len(rows), expected[1].size(1), expected[2].size(1)))
            self.assertEqual(layout.slots, addresses.tolist())
            self.assertTrue(torch.equal(host, baseline._host[:host.numel()]))
            # Mutating the retained action/outcome before the deferred hash
            # must not affect staging, evidence, or a different player's row.
            for retained, item, answer in zip(layout.retained(), rows, moves, strict=True):
                self.assertEqual(retained.tobytes(), item['row'])
                self.assertTrue(retained.flags.owndata)
                retained[2:4] = (answer, 1)
            ref.send(0, moves)
            opt.send(0, moves)
        self.assertEqual(completed, [(0, [2, 48]), (1, [0, 0, 7])])
        self.assertEqual([x.digest() for x in ref.hashes], [x.digest() for x in opt.hashes])
        self.assertEqual(ref.process.stdin.getvalue(), opt.process.stdin.getvalue())
        self.assertEqual(opt.remaining, [0])

    def test_both_decoders_reject_hidden_labels_duplicate_deals_and_incomplete_bytes(self):
        first, second = request(0, 'runner', 3, 4), request(1, 'corp', 2, 1)
        bad = [[first, first], [second, first]]
        for k in (0, 1, 2, 3, 4, -1):
            row = np.frombuffer(second['row'], dtype='<i2').copy()
            row[k] = 5
            bad.append([first, dict(second, row=row.tobytes())])
        wires = [b''.join(frame(rows, magic=MAGIC)) for rows in bad]
        wires.extend([b''.join(frame([first, second], magic=MAGIC))[:-1],
                      b''.join(frame([first, second], magic=MAGIC+4))])
        for wire in wires:
            for reference in (True, False):
                with self.assertRaises((ValueError, EOFError)):
                    reader(wire, reference=reference).receive(0)

    def test_wrong_pilot_illegal_move_and_bad_terminal_cannot_pass(self):
        jobs = [dict(index=0, corp='net', runner='past')]
        with self.assertRaises(ValueError):
            reader(b'', jobs=jobs, width=1)
        with self.assertRaises(ValueError):
            reader(b'', lists_wire=True)
        wire = b''.join(frame([request(0, 'corp', 3, 2)], magic=MAGIC))
        wire += b''.join(frame([], done=[(0, 1, 4, 2)], magic=MAGIC))
        for reference in (True, False):
            d = reader(wire, jobs=[dict(index=0, corp='net', runner='net')], width=1, reference=reference)
            d.receive(0)
            with self.assertRaises(RuntimeError):
                d.receive(0)
            with self.assertRaises(ValueError):
                d.send(0, [2])
            d.send(0, [1])
            with self.assertRaises(ValueError):
                d.receive(0)


if __name__ == '__main__':
    unittest.main()
