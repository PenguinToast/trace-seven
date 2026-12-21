"""E949. Verify opening clusters, chance coupling and shared controls."""
import unittest

from opening_noise import panel
from test_identity_transfer import grid


def sample(a, b, c, d):
    return [([dict(games=grid(a)), dict(games=grid(b))],
             [dict(games=grid(c)), dict(games=grid(d))]) for _ in range(2)]


class Noise(unittest.TestCase):
    def test_matching_and_shared_control(self):
        pairs = sample(False, False, True, True)
        for seat in ('corp', 'runner'):
            row = panel(pairs, seat, ('medium', 'guarded', 'past'))
            self.assertEqual(row['games_per_panel'], 192)
            self.assertEqual(row['redraw_flips'], 192)
            self.assertEqual(row['paired_sibling_se'], 0)
            self.assertEqual(row['score_se'], 12.5)
            self.assertAlmostEqual(row['separate_sibling_se']**2, 312.5)
            self.assertEqual(row['minus_hard_se'], row['score_se'])
        # All three rival results move together on each opening.
        for before, _ in pairs:
            for entry in before:
                for game in entry['games'].values():
                    for r in ('medium', 'guarded', 'past'):
                        game.winners['hard', r] = 'runner'
        row = panel(pairs, 'corp', ('medium', 'guarded', 'past'))
        self.assertEqual(row['minus_hard_se'], 0)
        self.assertEqual(row['outcomes'], [[0, 0], [192, 96]])

    def test_opposite_and_absent_movement(self):
        row = panel(sample(True, False, False, True), 'corp', ('hard',))
        self.assertEqual(row['sibling_disagreements_same'], 64)
        self.assertEqual(row['sibling_disagreements_fresh'], 0)
        self.assertEqual(row['score_se'], 0)
        self.assertEqual(row['paired_over_separate_variance'], 2)
        same = panel(sample(True, False, True, False), 'runner', ('hard',))
        self.assertIsNone(same['paired_over_separate_variance'])
        self.assertEqual(same['redraw_flips'], 0)

    def test_inconsistent_control_or_duplicated_rival(self):
        pairs = sample(True, False, True, False)
        next(iter(pairs[1][0][1]['games'].values())).winners['hard', 'hard'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Different controls'):
            panel(pairs, 'corp', ('hard',))
        with self.assertRaisesRegex(ValueError, 'duplicated'):
            panel(pairs, 'corp', ('hard', 'hard'))


if __name__ == '__main__':
    unittest.main()
