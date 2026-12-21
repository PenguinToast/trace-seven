"""Exercise physical-copy distance and simultaneous registration support."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import registration_support as study


def deck(side, identity, **cards):
    return dict(side=side, identity=identity, cards=cards)


class Support(unittest.TestCase):
    def test_distance_is_symmetric_and_handles_size_changes_and_repeated_titles(self):
        a = dict(x=3, y=1)
        for b, expected in ((a, 0), (dict(x=1, y=3), 2), (dict(x=1), 3), (dict(x=2, y=1, z=3), 3)):
            self.assertEqual(study.distance(a, b), expected)
            self.assertEqual(study.distance(b, a), expected)

    def test_pair_distance_requires_simultaneous_proximity_on_both_sides(self):
        ref = [deck('corp', 'A', a=3, b=3, c=3, d=3), deck('runner', 'B', e=3, f=3, g=3, h=3)]
        training = ref + [deck('corp', 'A', a=2, i=3, j=3, k=3, l=1), deck('runner', 'B', e=1, m=3, n=3, o=3, p=2)]
        close = study.proximity(ref, training)
        rows = study.support(ref, [(0, 1)], training, [(0, 3), (2, 1)], close)
        self.assertEqual((rows['corp']['exact'], rows['runner']['exact']), (1, 1))
        self.assertEqual(rows['cells'], dict(supported=1, exact=0, titles=0, within_10=1, minimum=10, median=10))
        outside = study.support(ref, [(0, 1)], training, [(0, 3)], close)
        self.assertEqual((outside['cells']['minimum'], outside['cells']['within_10']), (11, 0))

    def test_identity_exposure_counts_once_when_multiple_families_match(self):
        ref = [deck('corp', 'A', x=2, y=1), deck('runner', 'B', z=1), deck('runner', 'B', k=1)]
        training = [deck('corp', 'A', x=1, y=2), ref[1], deck('corp', 'C', x=2, y=1)]
        close = study.proximity(ref, training)
        cells = [(0, 1), (0, 2)]
        rows = study.support(ref, cells, training, [(0, 1), (2, 1)], close)
        self.assertEqual((rows['identity_pairs'], rows['identity_positions']), (1, 1))
        self.assertEqual((rows['cells']['supported'], rows['cells']['titles'], rows['cells']['exact']), (2, 1, 0))
        missing = study.support(ref, cells, training, [(2, 1)], close)
        self.assertEqual(missing['identity_positions'], 0)
        self.assertIsNone(missing['cells']['minimum'])
        self.assertIsNone(missing['cells']['median'])


if __name__ == '__main__':
    unittest.main()
