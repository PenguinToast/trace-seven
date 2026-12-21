"""Public prices and one-action interventions on ordinary compact menus."""
import json
import unittest

import numpy as np

from turn_price import Detector, Trial, audit


IDS = ('palisade', 'cleaver', 'marjanah', 'ping', 'buzzsaw', 'flyswatter', 'makler',
       'cats_cradle', 'cezve', 'penumbral_toolkit', 'azimat')
DETECTOR = Detector(IDS)
GAME = dict(winner='corp', steps=311, reason='points', corp='id1', runner='id2')


def menu(bank=2):
    state = np.zeros(48, dtype=np.int32)
    state[[0, 1, 2, 3, 13, 14, 23]] = [1, 1, 4, 2, bank, 2, 4]
    board = np.zeros((8, 32), dtype=np.int32)
    board[0, [0, 1, 12]] = [2, 13, 3]  # Cleaver
    board[1, [0, 1, 8]] = [9, 13, 0]   # Cezve
    for i, ordinal in [(2, 1), (6, 4)]:
        board[i, [1, 2, 5, 8, 13]] = [14, ordinal, 1, 1, int(ordinal == 4)]
        board[i+1, [0, 1, 2, 3, 5, 12, 21]] = [1, 15, ordinal, 1, 1, 4, i+1]
    board[4:6, 1] = 14
    board[4:6, 2] = [2, 3]
    actions = np.zeros((4, 36), dtype=np.int32)
    # The remote, though listed first, loses ties to HQ.
    actions[:, [1, 3]] = [[3, 7], [1, 0], [2, 0], [3, 3]]
    return state, board, actions


class PublicPrices(unittest.TestCase):
    def test_before_sampling_counts_main_menus_and_destinations_separately(self):
        trial = Trial(DETECTOR)
        for bank in [1, 3, 4, 5]:
            self.assertIsNone(trial.observe(*menu(bank)))
            self.assertEqual(trial.choose(2), 2)
        root = trial.observe(*menu())
        self.assertEqual((root['attack'], root['credit'], root['price']), (3, 1, 3))
        self.assertEqual(trial.choose(2), 2)
        result = trial.finish(GAME)
        self.assertEqual(result['exposure'], dict(main=5, basic=10, priced=10, below_short=2,
                                                 short=2, exact=2, spare=2, above_spare=2))
        self.assertEqual(result['event']['choice'], 'other')
        self.assertEqual(result['follow'], 'game-ended')

    def test_public_funds_bad_publicity_run_tolls_and_click_taxes(self):
        s, b, a = menu()
        b[1, 8] = 1
        hq, remote = DETECTOR.scan(s, b, a)
        self.assertEqual((hq['budget'], remote['budget']), ('exact', 'short'))
        s[12] = 1
        a[3, 5] = 2
        hq, remote = DETECTOR.scan(s, b, a)
        self.assertEqual((hq['budget'], remote['budget']), ('short', 'exact'))
        a[3, 6] = 2
        b[1, 0] = 10
        sole, = DETECTOR.scan(s, b, a)
        self.assertTrue(sole['remote'])
        self.assertEqual(sole['budget'], 'spare')
        b[1, 0] = 11  # Azimat can pay for trashing, not a breaker.
        self.assertEqual(DETECTOR.scan(s, b, a)[0]['budget'], 'exact')

    def test_ignores_unknown_ice_non_rig_and_ineligible_menus(self):
        for place, index, value in [
            (0, 0, 0), (0, 1, 0), (0, 3, 3), (0, 14, 1), (0, 24, 7),
            (1, (0, 1), 2), (1, (0, 1), 17), (1, (0, 6), 1), (1, (0, 0), 5),
            (2, (1, 1), 2), (2, (1, 6), 2),
        ]:
            data = menu()
            data[place][index] = value
            self.assertEqual(DETECTOR.scan(*data), [], (place, index, value))
        for index, value in [((3, 5), 0), ((3, 6), 1), ((3, 0), 0), ((2, 5), 2),
                             ((2, 8), 0), ((3, 21), 0)]:
            s, b, a = menu()
            b[index] = value
            sole, = DETECTOR.scan(s, b, a)
            self.assertTrue(sole['remote'])

    def test_eight_print_pairs_and_prior_success(self):
        s, b, a = menu()
        for ice, strength, terms in [
                (1, 4, [(2, 3, 3), (3, 1, 5), (7, 2, 4)]),
                (4, 1, [(2, 3, 1), (3, 1, 2), (7, 2, 2)]),
                (6, 0, [(5, 3, 1), (8, 1, 1)])]:
            b[3, [0, 12]] = [ice, strength]
            for breaker, power, price in terms:
                b[0, [0, 12]] = [breaker, power]
                for prior in [0, 1]:
                    s[28] = prior
                    first = DETECTOR.scan(s, b, a)[0]
                    self.assertFalse(first['remote'])
                    self.assertEqual(first['price'], price - int(breaker == 3 and s[28]))


class Intervention(unittest.TestCase):
    def play(self, arm, sampled=3, change=None, result=GAME):
        t = Trial(DETECTOR, arm)
        corp = menu()
        corp[0][0] = 0
        if change == 'state':
            corp[0][12] = 1
        self.assertIsNone(t.observe(*corp))
        t.choose(int(change == 'draw'))
        t.observe(*menu())
        self.assertEqual(t.choose(sampled, [.1, .2, .3, .4]), 1 if arm == 'credit' else sampled)
        # An intervening paid ability is not the next main decision.
        prompt = menu()
        prompt[0][3] = 3
        t.observe(*prompt)
        self.assertEqual(t.choose(2), 2)
        next_menu = menu(3)
        next_menu[0][14] = 1
        next_menu[2][[0, 3]] = next_menu[2][[3, 0]]
        t.observe(*next_menu)
        self.assertEqual(t.choose(0), 0)
        # A second short menu must remain untouched.
        later = menu()
        later[0][2] += 1
        t.observe(*later)
        t.choose(2 if change != 'suffix' else 3)
        return json.loads(json.dumps(t.finish(result)))

    def test_only_first_action_overridden_and_no_follow_forced(self):
        base = self.play('baseline')
        alt = self.play('credit', change='suffix', result=dict(GAME, winner='runner'))
        audit(base, alt)
        self.assertFalse(base['changed'])
        self.assertTrue(alt['changed'])
        self.assertEqual(alt['event']['choice'], 'attack')
        self.assertEqual(alt['event']['p_credit'], .2)
        self.assertEqual(alt['follow'], 'same-run')
        self.assertEqual(alt['prefix'], base['prefix'])
        self.assertNotEqual(alt['trace'], base['trace'])

    def test_draw_required_and_prefix_covers_both_seats_and_root(self):
        t = Trial(DETECTOR, 'credit')
        t.observe(*menu())
        with self.assertRaises(ValueError):
            t.finish(GAME)
        with self.assertRaises(ValueError):
            t.observe(*menu())
        self.assertEqual(t.choose(0), 1)
        with self.assertRaises(ValueError):
            t.choose(2)
        base = self.play('baseline')
        for change in ['state', 'draw']:
            with self.assertRaises(ValueError):
                audit(base, self.play('credit', change=change))
        with self.assertRaises(ValueError):
            audit(base, self.play('credit', sampled=2))

    def test_noop_requires_full_equality_even_if_winner_matches(self):
        base = self.play('baseline', sampled=1)
        alt = self.play('credit', sampled=1)
        audit(base, alt)
        self.assertFalse(alt['changed'])
        for edited in [self.play('credit', sampled=1, change='suffix'),
                       dict(alt, steps=312), dict(alt, lists=['different'])]:
            with self.assertRaises(ValueError):
                audit(base, edited)

    def test_no_eligible_menu_and_explicit_cap_are_retained(self):
        results = []
        for arm in ['baseline', 'credit']:
            trial = Trial(DETECTOR, arm)
            self.assertIsNone(trial.observe(*menu(3)))
            self.assertEqual(trial.choose(2), 2)
            results.append(trial.finish(dict(steps=24000, step_cap=24000)))
        audit(*results)
        self.assertIsNone(results[0]['event'])
        self.assertEqual(results[0]['step_cap'], 24000)


if __name__ == '__main__':
    unittest.main()
