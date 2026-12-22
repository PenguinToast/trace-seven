"""Check whole-turn reweighting and paired registration resampling."""
import unittest

import numpy as np

import successor_window as study


def field():
    # Two menus per game, one in each of two consecutive rounds.
    game = np.repeat(np.arange(4*study.N), 2)
    z = np.zeros((2*len(game), 192), dtype=np.float16)
    z[::2, 0] = 1
    data = dict(game=game, match=game % study.N, turn=np.tile([1, 2], len(game)//2),
                chosen=np.zeros_like(game), n=np.full_like(game, 2), z=z,
                p=np.full(len(z), .5), terminal=np.ones(len(game)))
    v = np.zeros(192)
    # First interval rises from .5 to .75. Its likelihood ratio is 1.5.
    v[0] = np.log(3)
    slots = [dict(model2=v, direct2=v*0, shuffle2=-v) for _ in range(4)]
    return data, slots


class SuccessorWindow(unittest.TestCase):
    def test_second_turn_and_empty_starts(self):
        data, slots = field()
        result = study.measure(data, slots, held=1)
        self.assertEqual((result['registrations'], result['games'], result['rows'],
                          result['windows']), (143, 572, 1144, 3432))
        # Starts one and two contribute. Four later starts contribute zero.
        # The next-only intervention affects menu two at start one only.
        summaries = result['scores']
        for phase, expected in [('turn', 1.), ('next', .5), ('both', 1.75), ('across', .25)]:
            score = summaries['model2_minus_direct2'][phase]
            np.testing.assert_allclose(score['paired95'], [expected*50/6]*2)
            self.assertAlmostEqual(score['pp'], expected*50/6)
        self.assertAlmostEqual(summaries['model2_minus_shuffle2']['both']['pp'], 3*50/6)
        w = result['weights']['model2']['both']
        self.assertAlmostEqual(w['peak'], 2.25)
        self.assertAlmostEqual(w['mean'], (2.25+1.5+4)/6)
        self.assertAlmostEqual(w['ess_fraction'], (2.25+1.5+4)**2/(6*(2.25**2+1.5**2+4)))

    def test_shared_registration_draws_and_other_folds_excluded(self):
        data, slots = field()
        # Opposing residuals on sibling learners cancel for every registration.
        # A resampler treating learners independently would have a wider interval.
        same = (data['game']//study.N < 2) == (data['match'] % 2 == 0)
        data['terminal'][~same] = -1
        data['terminal'][data['match'] % 3 != 0] = 2
        result = study.measure(data, slots, held=0)
        self.assertEqual(result['registrations'], 144)
        np.testing.assert_allclose(result['scores']['shuffle2_minus_direct2']['both']['paired95'],
                                   [0., 0.], atol=1e-12)

    def test_misaligned_deals_and_missing_methods_rejected(self):
        data, slots = field()
        with self.assertRaises(ValueError):
            study.measure(dict(data, match=data['match'][::-1]), slots, held=2)
        slots[1].pop('direct2')
        with self.assertRaises(ValueError):
            study.measure(data, slots, held=2)


if __name__ == '__main__':
    unittest.main()
