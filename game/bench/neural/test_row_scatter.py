"""Build row_scatter.rs first, or point TRACE7_ROW_SCATTER_LIBRARY at its cdylib."""
import os
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit
from resident import Resident
from row_scatter import Scattered
from test_belief_loss import SPEC, seat


LIB = Path(os.getenv('TRACE7_ROW_SCATTER_LIBRARY', '.neural/row-e790/row_scatter.dll'))


def trajectory(side, count):
    source = seat(side)
    rows, behavior = [], []
    for j in range(count):
        row = source.rows[j % len(source.rows)].copy()
        if j == 16:
            row = np.concatenate((row[:180], np.full(32, 7, np.int16), row[180:], row[-1:]))
            row[0] += 1
        row[3] = source.result if j+1 == count else 0
        row[8] = j
        rows.append(row)
        behavior.append((-float(j), .1, np.full(16, j + side/2, np.float32)))
    seq = Sequence(rows, source.result, behavior)
    credit(seq, .8, .95)
    return seq


@unittest.skipUnless(LIB.is_file(), 'Build the row scatter library')
class RowScatter(unittest.TestCase):
    def test_boundary_padding_every_field_and_shuffled_gather(self):
        torch.set_num_threads(1)
        seats = [trajectory(i % 2, n) for i, n in enumerate((17, 1, 16, 35))]
        seats[0].rows[0].flags.writeable = False
        ref = Resident(seats, SPEC, 16, 'cpu', beliefs=False)
        got = Scattered(seats, SPEC, LIB)
        self.assertEqual(vars(ref).keys(), vars(got).keys())
        self.assertIs(got.sequences, seats)
        for key, value in vars(ref).items():
            other = getattr(got, key)
            if torch.is_tensor(value):
                torch.testing.assert_close(other, value, rtol=0, atol=0, check_stride=True)
            else:
                self.assertEqual(other, value)
        self.assertEqual(got.info[15:18, 5].tolist(), [16, 69, 69])
        # Mutate the source after staging. Both tables must already own their
        # storage, including each observed hidden vector and the credit targets.
        seats[0].rows[16].fill(-2)
        seats[0].behavior[16][2].fill(-2)
        seats[0].advantages.fill(-2)
        blocks = [(seats[3], 32), (seats[0], 16), (seats[1], 0), (seats[0], 0)]
        torch.testing.assert_close(got.gather(blocks, 16, False), ref.gather(blocks, 16, False),
                                   rtol=0, atol=0, check_stride=True)
        with self.assertRaises(ValueError):
            got.gather(blocks, 16, True)

    def test_reject_malformed_buffers_and_illegal_moves(self):
        seq = seat(0)
        row = seq.rows[0]
        odd = np.frombuffer(b'X'+row.tobytes(), dtype=np.int16, offset=1)
        for bad in (None, row[:-1], row[:3], row.astype(np.int32), row.reshape(1, -1),
                    np.repeat(row, 2)[::2], odd, row.astype('>i2')):
            seq.rows[0] = bad
            with self.assertRaises(ValueError):
                Scattered([seq], SPEC, LIB)
        for field, bad in ((0, 0), (0, 32767), (1, -1), (2, -1), (2, row[1])):
            seq.rows[0] = row.copy()
            seq.rows[0][field] = bad
            with self.assertRaises(ValueError):
                Scattered([seq], SPEC, LIB)

    def test_only_distinct_credited_v2_seats(self):
        seq = seat(0)
        for seats, spec in (([], SPEC), ([seq, seq], SPEC), ([seq], dict(SPEC, version=1)),
                            ([seq], dict(SPEC, dimensions=dict(state=48, board=32, actions=24)))):
            with self.assertRaises(ValueError):
                Scattered(seats, spec, LIB)
        for key, bad in (('value_weights', np.ones(5)), ('returns', None), ('advantages', np.ones(1)),
                         ('rows', []), ('behavior', None)):
            seq = seat(0)
            setattr(seq, key, bad)
            with self.assertRaises(ValueError):
                Scattered([seq], SPEC, LIB)


if __name__ == '__main__':
    unittest.main()
