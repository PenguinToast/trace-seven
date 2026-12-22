"""Window effects are paired on the full field, with Hard held separate."""
import unittest

import list_window_report as study


class Reports(unittest.TestCase):
    def test_added_turn_and_interaction_with_unchanged_games(self):
        keys = [((i, j), None) for i in reversed(range(12)) for j in range(12)]
        cells = {}
        for i in range(144):
            for origin in study.run.ORIGINS:
                for rival in study.FIELD:
                    # Half the field never changes. A0 wins with turn
                    # one visible. Hard reverses the effect for all learners.
                    winners = {'both'} if rival == 'hard' else {'open', 'second'}
                    if rival != 'hard' and origin != 'a0':
                        winners.add('first')
                    cells[i, origin, rival] = {
                        arm: dict(winner='runner' if i < 72 and arm in winners else 'corp')
                        for arm in study.run.ARMS}
        results = study.score(cells, keys)
        pool = results['transfer']
        self.assertEqual(pool['n_each'], 1728)
        self.assertEqual(pool['wins'], dict(open=864, first=648, second=864, both=0))
        effects = pool['effects']
        self.assertEqual(effects['open_minus_both']['pp'], 50)
        self.assertEqual(effects['first_minus_both']['pp'], 37.5)
        self.assertEqual(effects['first_minus_both']['by_learner'], [0, 50, 50, 50])
        self.assertEqual(effects['open_minus_first']['pp'], 12.5)
        self.assertEqual(effects['open_minus_second']['pp'], 0)
        self.assertEqual(effects['interaction']['pp'], -37.5)
        self.assertEqual(results['hard']['effects']['first_minus_both']['pp'], -50)
        for group, table in results.items():
            adjusted = {k for k, v in table['effects'].items() if 'adjusted_family95' in v}
            self.assertEqual(adjusted, set(study.PRIMARY) if group == 'transfer' else set())
        del cells[0, 'a0', 'medium']
        with self.assertRaisesRegex(ValueError, 'complete paired grid'):
            study.score(cells, keys)


if __name__ == '__main__':
    unittest.main()
