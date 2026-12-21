"""E1173. Check alignment of pre-action values and public turns to replay counts."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_capture as probe


class TurnCapture(unittest.TestCase):
    def test_boundaries_are_local_to_each_game_and_match_the_verified_choice_counts(self):
        n = 2*probe.SIZE
        rows = dict(values=np.linspace(-1, 1, 2*n, dtype=np.float32),
                    turns=np.tile(np.array([[1, 1], [3, 0]], np.int16), (n, 1)),
                    ends=np.arange(2, 2*n+1, 2, dtype=np.int64),
                    winners=np.tile(np.array([-1, 1], np.int8), n//2))
        counts = np.array([[1], [3], [2], [2]]).repeat(probe.SIZE, axis=1)
        games = list(probe.validate(rows, 1, counts))
        self.assertEqual([g[1] for g in games[:2]], [-1, 1])
        np.testing.assert_array_equal(games[-1][0], rows['values'][-2:])
        with self.assertRaises(ValueError):
            list(probe.validate(rows, 0, counts))
        for field, idx, value in [('values', 2, np.nan), ('turns', (0, 0), 4), ('turns', (4, 1), 2),
                                  ('winners', 1, 0), ('ends', 21, 47)]:
            invalid = {k: v.copy() for k, v in rows.items()}
            invalid[field][idx] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                list(probe.validate(invalid, 1, counts))


if __name__ == '__main__':
    unittest.main()
