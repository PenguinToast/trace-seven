import unittest

from replicated_curves import aggregate, tally
from scorecard import Deal


class PairedProgress(unittest.TestCase):
    @staticmethod
    def panel(winners):
        deal = Deal(('A', 'B'), ('x', 'y'), ('corp-1', 'runner-2'))
        for rival, winner in zip(('medium', 'guarded'), winners, strict=True):
            deal.winners[rival, 'net'] = winner
            deal.winners[rival, 'hard'] = 'runner'
            deal.winners['net', rival] = 'runner'
            deal.winners['hard', rival] = 'runner'
        return {}, [deal]

    def test_count_opposite_flips_within_an_opening_and_assign_own_family(self):
        panels = {'direct': self.panel(['corp', 'corp']), 'lane0-16': self.panel(['runner', 'corp']),
                  'lane0-40': self.panel(['corp', 'runner'])}
        def read(seat):
            return tally(panels, 'lane0', seat, ('medium', 'guarded'))
        runner, corp = read('runner'), read('corp')
        self.assertEqual(runner['families']['runner'], dict(games=2, control=2, direct=0, at16=1,
                                                            at40=1, gains=1, losses=1))
        self.assertEqual(corp['families']['corp'], dict(games=2, control=0, direct=0, at16=0,
                                                        at40=0, gains=0, losses=0))
        self.assertEqual(aggregate([runner])['vs_control_pp'], -50)
        self.assertEqual(aggregate([runner])['late_pp'], 0)
        panels['lane0-40'][1][0].capped['medium', 'net'] = True
        with self.assertRaises(ValueError):
            read('runner')

    def test_reject_inconsistent_flips_or_unequal_grid_counts(self):
        row = dict(games=10, control=7, direct=5, at16=6, at40=7, gains=3, losses=2)
        self.assertEqual(aggregate([row, row])['late_pp'], 10)
        for bad in (dict(row, games=8), dict(row, gains=2)):
            with self.assertRaises(ValueError):
                aggregate([row, bad])


if __name__ == '__main__':
    unittest.main()
