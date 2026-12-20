"""CPU round trips from actual native credit to the reciprocal learner."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import reciprocal_tapes as tapes


SIDES = ('corp', 'runner', 'corp')


def histories():
    results, trajectories = [], []
    for deal, menus in enumerate(((1, 2, 3, 1, 4), (2, 1), (1,))):
        winner = ('runner', 'runner', 'corp')[deal]
        results.append(dict(i=deal, winner=winner))
        for seat, side in enumerate(('corp', 'runner')):
            trajectory = []
            for i, actions in enumerate(menus):
                b = 4 + i + seat
                row = np.arange(52 + 33*b + 36*actions, dtype='<i2')
                outcome = (1 if side == winner else -1) if i+1 == len(menus) else 0
                row[:5] = (b, actions, actions-1, outcome, seat)
                row[-b:] = -1
                hidden = np.linspace(-.8, .7, 192, dtype='<f4')
                hidden[:3] = (-0., deal / 3, i / 8)
                logp = float(np.float32(-.7)) if actions > 1 else -0.
                trajectory.append((row, logp, float(np.float32(.7 - .2*i)), hidden))
            trajectories.append(trajectory)
    seqs, *_ = native._prepare_credit(results, trajectories, 3, False, None)
    return [seqs[0], seqs[3], seqs[4]]


class ReciprocalTapes(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.file = Path(directory.name)/'peer.bin'

    def test_native_round_trip_preserves_all_ppo_inputs_after_unlink(self):
        seats = histories()
        receipt = tapes.write(self.file, seats)
        raw = self.file.read_bytes()
        self.assertEqual(receipt, dict(bytes=len(raw), sha256=sha256(raw).hexdigest(),
                                       seats=3, rows=8, decisions=4))
        with self.assertRaises(FileExistsError):
            tapes.write(self.file, seats)
        loaded = tapes.read(self.file, json.loads(json.dumps(receipt)), SIDES)
        self.file.unlink()
        for old, new in zip(seats, loaded, strict=True):
            self.assertEqual(old.result, new.result)
            self.assertEqual(old.returns.tobytes(), new.returns.tobytes())
            self.assertEqual(old.advantages.tobytes(), new.advantages.tobytes())
            for before, after in zip(old.rows, new.rows, strict=True):
                self.assertEqual(after.dtype, np.dtype('<i2'))
                self.assertEqual(before.tobytes(), after.tobytes())
            for before, after in zip(old.behavior, new.behavior, strict=True):
                self.assertTrue(type(after[0]) is type(after[1]) is float)
                self.assertEqual([v.hex() for v in before[:2]], [v.hex() for v in after[:2]])
                self.assertEqual(before[2].tobytes(), after[2].tobytes())
        self.assertEqual(tapes.write(self.file, loaded), receipt)

    def test_rejects_duplicate_partial_or_modified_inputs_and_cleans_up(self):
        for mutate in (
            lambda s: s.__setitem__(1, s[0]),
            lambda s: s[1].rows.pop(),
            lambda s: s[1].rows[0].__setitem__(4, 0),
            lambda s: s[1].rows[0].__setitem__(2, 2),
            lambda s: s[1].rows[0].__setitem__(3, 1),
            lambda s: s[1].rows[0].__setitem__(-1, 5),
            lambda s: s[1].rows.__setitem__(0, s[1].rows[0].astype('<i4')),
            lambda s: setattr(s[1], 'result', -1),
            lambda s: setattr(s[1], 'value_weights', np.ones(2)),
            lambda s: s[1].returns.__setitem__(0, 0.),
            lambda s: s[1].advantages.__setitem__(0, 0.),
            lambda s: s[1].behavior[0][2].__setitem__(0, np.inf),
            lambda s: s[1].behavior.__setitem__(0, (-.7, *s[1].behavior[0][1:])),
            lambda s: s[1].behavior.__setitem__(0, (-1., .5, np.zeros(191, '<f4'))),
        ):
            with self.subTest(change=mutate):
                seats = histories()
                mutate(seats)
                with self.assertRaises(ValueError):
                    tapes.write(self.file, seats)
                self.assertFalse(self.file.exists())

    def test_wrong_seat_receipt_truncation_and_corruption(self):
        receipt = tapes.write(self.file, histories())
        for key, value in (('seats', 2), ('rows', 9), ('decisions', 5), ('bytes', 7),
                           ('sha256', '0'*64), ('decisions', True)):
            with self.assertRaises(ValueError):
                tapes.read(self.file, dict(receipt, **{key: value}), SIDES)
        with self.assertRaises(ValueError):
            tapes.read(self.file, receipt, ('runner', 'corp', 'corp'))
        data = self.file.read_bytes()
        for bad in (data[:-1], data+b'0', data[:85]+bytes([data[85]^1])+data[86:]):
            self.file.write_bytes(bad)
            with self.assertRaises(ValueError):
                tapes.read(self.file, receipt, SIDES)

    def test_recheck_order_result_behavior_and_credit_even_with_updated_hash(self):
        receipt = tapes.write(self.file, histories())
        original = self.file.read_bytes()
        first = tapes._FILE.size
        header = tapes._SEAT.unpack_from(original, first)
        step = first + tapes._SEAT.size + 2*header[-1]
        for field in (0, 1, 2, 3, 4):
            bad = bytearray(original)
            fields = list(header)
            fields[field] = (1, 1, 1, 0, 2**62)[field]
            tapes._SEAT.pack_into(bad, first, *fields)
            self.assert_invalid_rehashed(bad, receipt)
        for offset, value in ((step, 1.), (step+4, -2.), (step+8, np.nan), (-4, 0.)):
            bad = bytearray(original)
            bad[offset:offset+4 if offset != -4 else None] = np.array(value, '<f4').tobytes()
            self.assert_invalid_rehashed(bad, receipt)

    def assert_invalid_rehashed(self, bad, receipt):
        self.file.write_bytes(bad)
        with self.assertRaises(ValueError):
            tapes.read(self.file, dict(receipt, sha256=sha256(bad).hexdigest()), SIDES)


if __name__ == '__main__':
    unittest.main()
