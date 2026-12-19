"""Whole-schedule invariants for the identity pairing experiment."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_probe as probe


def fixture():
    # 605 card IDs, four rated identities and four unrated lesson identities.
    pairs = []
    for i, fmt in enumerate(probe.POOL):
        c, r = (f'c{i % 2}', f'r{1 - i % 2}') if i < 430 else (fmt+'-corp', fmt+'-runner')
        pairs.append([dict(side='corp', format=fmt, identity=c, cards={f'a{i % 430}': 1}),
                      dict(side='runner', format=fmt, identity=r, cards={f'b{i % 175}': 1 + i // 175})])
    return dict(rounds=[dict(seed=f'test/{i}/0', games=432, parallel=128, pairs=pairs) for i in range(4)])


class Pairing(unittest.TestCase):
    def test_fit_uses_own_seat_wins_and_shrinks_rare_identities(self):
        ratings = probe.fit([('c', 'r', 'corp'), ('c', 'rr', 'runner'), ('cc', 'rr', 'corp')])
        self.assertEqual(ratings['c'], round(1e6 * (1 + 20 * 2/3) / 22))
        self.assertEqual(ratings['r'], round(1e6 * (20 / 3) / 21))
        self.assertGreater(ratings['cc'], ratings['c'])
        self.assertGreater(ratings['rr'], ratings['r'])
        with self.assertRaises(ValueError):
            probe.fit([('c', 'r', 'corp'), ('r', 'rr', 'runner')])

    def test_no_collision_with_an_existing_registration_even_under_a_different_name(self):
        pairs = fixture()['rounds'][0]['pairs'][:2]
        ranks = [([0, 1], [1, 0])]
        alternate = probe.pairings(ranks, pairs, set())
        self.assertEqual(alternate[0], [pairs[0][0], pairs[1][1]])
        blocked = tuple(probe.signature(dict(deck, name='other')) for deck in alternate[1])
        self.assertEqual(probe.pairings(ranks, pairs, {blocked}), pairs)

    def test_pairing_preserves_chance_format_multiplicity_and_held_slots(self):
        ratings = dict(c0=300000, c1=700000, r0=300000, r1=700000)
        raw = probe.encode(fixture()) + b'\n'
        with patch.object(probe, 'RATINGS_SHA', sha256(probe.encode(ratings, sort=True)).hexdigest()):
            paired = probe.transform(raw, ratings)
            self.assertEqual(paired, probe.transform(raw, ratings))
            with self.assertRaisesRegex(ValueError, 'ratings'):
                probe.transform(raw, dict(ratings, c0=300001))
            with self.assertRaisesRegex(ValueError, 'registration'):
                probe.transform(raw.replace(b'"standard"', b'"open"', 1), ratings)
        old, new = json.loads(raw)['rounds'], json.loads(paired)['rounds']
        self.assertEqual(old[0], new[0])
        used = set()
        for a, b in zip(old[1:], new[1:], strict=True):
            self.assertEqual(a['seed'], b['seed'])
            self.assertEqual([c for c, _ in a['pairs']], [c for c, _ in b['pairs']])
            self.assertEqual(Counter(probe.encode(r) for _, r in a['pairs']),
                             Counter(probe.encode(r) for _, r in b['pairs']))
            selected = {j for slots, _ in probe.ranked_slots(a['seed'], a['pairs'], ratings) for j in slots}
            self.assertEqual(len(selected), 215)
            self.assertTrue(selected.isdisjoint({430, 431}))
            balanced = 0
            for j, (previous, current) in enumerate(zip(a['pairs'], b['pairs'], strict=True)):
                self.assertEqual(current[0]['format'], current[1]['format'])
                if current != previous:
                    self.assertIn(j, selected)
                    self.assertNotIn(probe.encode(current), used)
                    used.add(probe.encode(current))
                    balanced += ratings[current[0]['identity']] == ratings[current[1]['identity']]
            # Every original nonlesson pairing had opposite ratings. A random
            # permutation alone would align only about half the selected pairs.
            self.assertGreater(balanced, 150)


if __name__ == '__main__':
    unittest.main()
