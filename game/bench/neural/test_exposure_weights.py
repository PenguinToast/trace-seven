"""E1062 registration weights and decision exposure. No private artifacts required."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exposure_weights as exposure


def schedule():
    decks = []
    for fmt in ('standard', 'open', 'starter', 'boosted'):
        for identity in ('nbn_reality_plus', 'haas_bioroid_precision_design', 'a_teia_ip_recovery'):
            decks.append(dict(side='corp', identity=identity, format=fmt))
        decks.append(dict(side='runner', identity='arissana_rocha_nahu_street_artist', format=fmt))
    # A second Standard registration of the same Corp identity.
    decks.append(dict(decks[0], cards={'palisade': 2}))
    rows = []
    for counts in ((80, 60, 21), (90, 50, 21)):
        rows.append([[j, 3] for j, n in enumerate(counts) for _ in range(n)]
                    + [[j, 7] for j, n in enumerate((90, 90, 89), 4) for _ in range(n)]
                    + [[8, 11], [12, 15]])
    rows[0][0][0] = 16
    return dict(decks=decks, registrations=rows)


class ExposureTest(unittest.TestCase):
    def test_inverse_root_over_whole_schedule_by_identity_and_format(self):
        doc = schedule()
        for i, counts in enumerate(((80, 60, 21), (90, 50, 21))):
            w = exposure.weights(doc, i)
            self.assertEqual((w.shape, w.dtype), ((432,), np.float64))
            for block, totals, sizes in ((w[:161], [170, 110, 42], counts),
                                         (w[161:430], [180, 180, 178], (90, 90, 89))):
                expected = np.repeat(1/np.sqrt(totals), sizes)
                np.testing.assert_allclose(block, expected/expected.mean(), rtol=1e-12)
            np.testing.assert_array_equal(w[430:], 1)
        doc['decks'][16]['cards'] = {}
        doc['results'] = ['ignored']
        np.testing.assert_array_equal(w, exposure.weights(doc, 1))

    def test_resolve_after_both_caps_bind(self):
        w = exposure._scale([1000000, 100, 100, 100, 1])
        np.testing.assert_allclose(w, [.5, 5/6, 5/6, 5/6, 2], rtol=1e-12)

    def test_placebo_is_seeded_independently_by_round_within_same_format(self):
        doc = schedule()
        doc['registrations'][1] = doc['registrations'][0]
        control = exposure.weights(doc, 0, shuffle=1062)
        np.testing.assert_array_equal(control, exposure.weights(doc, 0, shuffle=1062))
        for other in (exposure.weights(doc, 0), exposure.weights(doc, 0, shuffle=0),
                      exposure.weights(doc, 1, shuffle=1062)):
            for lo, hi in ((0, 161), (161, 430)):
                np.testing.assert_array_equal(np.sort(control[lo:hi]), np.sort(other[lo:hi]))
                self.assertFalse(np.array_equal(control[lo:hi], other[lo:hi]))
        np.testing.assert_array_equal(control[430:], 1)

    def test_reject_bad_round_seed_and_corruption_in_other_update(self):
        for i, seed in ((-1, None), (True, 0), (0., 2), (2, 2), (0, -1), (0, 2**64), (0, False)):
            with self.subTest(i=i, seed=seed), self.assertRaises(ValueError):
                exposure.weights(schedule(), i, shuffle=seed)
        for pair in ([False, 3], [-1, 3], [17, 3], [3, 0], [4, 7], [0, 7], [0], [0, 3, 3]):
            doc = schedule()
            doc['registrations'][1][1] = pair
            with self.subTest(pair=pair), self.assertRaises(ValueError):
                exposure.weights(doc, 0)
        doc = schedule()
        row = doc['registrations'][1]
        row[-2:] = row[-2:][::-1]
        with self.assertRaises(ValueError):
            exposure.weights(doc, 0)
        row.pop()
        with self.assertRaises(ValueError):
            exposure.weights(doc, 0)

    def test_real_printed_identity_and_role(self):
        doc = schedule()
        exposure._catalogue(doc)
        for identity in ('arissana_rocha_nahu_street_artist', 'palisade', 'unknown'):
            doc['decks'][0]['identity'] = identity
            with self.subTest(identity=identity), self.assertRaises(ValueError):
                exposure._catalogue(doc)

    def test_verify_visible_corp_and_count_only_nontrivial_choices(self):
        row = np.zeros(52+2*32, dtype=np.int32)
        row[:2], row[52:54], row[84:86] = [2, 1], [42, 3], [12, 4]
        seat = exposure._Seat(42)
        seat.append(row)
        row[1] = 4
        seat.append(row)
        self.assertEqual((seat.rows, seat.voluntary), (2, 1))
        with self.assertRaises(ValueError):
            exposure._Seat(12).append(row)
        row[85] = 3
        with self.assertRaises(ValueError):
            exposure._Seat(42).append(row)

    def test_decision_shares_keep_schedule_groups_and_expand_per_choice(self):
        mass = np.arange(1, 9)
        w = np.repeat([.5, 1.5], 4)
        result = exposure._shares(np.arange(8), mass, {'arm': w}, list(range(8)))
        data = result['shares']['arm']
        expanded = np.repeat(w, mass)
        self.assertEqual(result['observations'], 36)
        self.assertAlmostEqual(data['top4'], 5/44)
        self.assertAlmostEqual(data['bottom4'], 39/44)
        self.assertAlmostEqual(data['mean_weight'], expanded.mean())
        self.assertAlmostEqual(data['effective_fraction'], expanded.mean()**2/np.mean(expanded**2))
        with self.assertRaises(ValueError):
            exposure._shares(np.arange(8), mass*0, {'arm': w}, list(range(8)))


if __name__ == '__main__':
    unittest.main()
