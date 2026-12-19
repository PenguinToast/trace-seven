"""Exact physical addressing for CPU frame-to-Resident staging."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit
from page_bench import Pages, PageResident, Resident, SPEC, fingerprint


def wire(slot, step, b, a):
    n = 52 + 33*b + 36*a
    data = np.arange(n, dtype='<i2') + slot*4000 + step
    data[:5] = b, a, -1, 0, slot % 2
    data[-b:] = -1
    return data.tobytes()


class PageTest(unittest.TestCase):
    def test_interleaved_then_repaired_seats_and_short_tail(self):
        pages = Pages(200000)
        pages.data[36:] = -301  # stale words in alignment gaps
        seats = [[], [], [], []]
        # The entire second game is retired and replayed into new slots.
        for i in range(33):
            for slot, n in enumerate((16, 33, 12, 1)):
                if i < n:
                    seats[slot].append(pages.append(wire(slot, i, 1+i%11, 1+i%5)))
        seats[2:] = [[pages.append(wire(slot, i, 3, 1+i)) for i in range(n)]
                     for slot, n in ((4, 3), (5, 18))]
        seqs = []
        for side, rows in enumerate(seats):
            rows[-1][3] = 1 if side % 2 else -1
            for row in rows:
                row[2] = row[1]-1
            seq = Sequence(rows, int(rows[-1][3]),
                           [(-.25, i/50, np.full(8, i+side, np.float32)) for i in range(len(rows))])
            credit(seq, .8, .95)
            seqs.append(seq)
        old = Resident(seqs, SPEC, 16, 'cpu', beliefs=False)
        new = PageResident(pages, seqs)
        self.assertEqual(new.board.data_ptr(), new.actions.data_ptr())
        self.assertEqual(fingerprint(old), fingerprint(new))
        blocks = [(s, i) for s in reversed(seqs) for i in range(0, len(s.rows), 16)]
        inputs, *aux = new.gather(blocks, 16, False)
        old_inputs, *old_aux = old.gather(blocks, 16, False)
        for x, y in zip((*inputs, *aux[:-1]), (*old_inputs, *old_aux[:-1]), strict=True):
            self.assertTrue(torch.equal(x, y))
            self.assertEqual(x.stride(), y.stride())

    def test_reject_incomplete_rows_labels_and_capacity(self):
        data = wire(0, 1, 5, 2)
        pages = Pages(2000)
        for malformed in (data[:-2], data[:-2]+b'\0\0', data[:4]+b'\0\0'+data[6:]):
            with self.assertRaises(ValueError):
                pages.append(malformed)
        with self.assertRaises(BufferError):
            Pages(300).append(data)
        row = pages.append(data)
        self.assertEqual(row.tobytes(), data)
        row[2] = row[1]
        self.assertEqual(np.frombuffer(data, '<i2')[2], -1)
        with self.assertRaisesRegex(ValueError, 'sampled action'):
            PageResident(pages, [Sequence([row], 1)])


if __name__ == '__main__':
    unittest.main()
