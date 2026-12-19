"""Test exact-list ranking, common exposure and diversity constraints."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_probe as pairing
from pairing_probe import encode, signature
import registration_pairing as matching
from test_pairing_probe import fixture


class RegistrationPairing(unittest.TestCase):
    def test_within_identity_effect_improves_own_strength_for_either_seat(self):
        model = SimpleNamespace(ratings=({'c': 600000, 'r': 450000}, .5),
                                copies={'a': .08, 'b': .05}, adjustment={'c': .12, 'r': .08})
        decks = [('c', (('a', 1),)), ('c', (('a', 3),)), ('r', (('b', 2),))]
        scores = matching.strengths(model, decks)
        self.assertEqual([scores[d] for d in decks], [160000, 320000, -80000])

    def test_protect_preserves_rare_pair_per_format_and_prefers_existing_fixed_slot(self):
        def game(fmt):
            return [dict(format=fmt, identity=i) for i in ('c', 'r')]
        rows = [dict(pairs=[game('standard')]), dict(pairs=[game('open'), game('standard')]),
                dict(pairs=[game('open')])]
        ranks = [[], [([0, 1], [1, 0])], [([0], [0])]]
        self.assertEqual(matching.protect(rows, ranks), {(1, 0)})
        ranks[-1] = []
        self.assertEqual(matching.protect(rows, ranks), set())

    def test_exact_matching_within_identities_retains_the_same_random_half_and_lessons(self):
        doc = fixture()
        original = doc['rounds']
        ratings = dict.fromkeys(('c0', 'c1', 'r0', 'r1'), 500000)
        # Each identity occurs at both strengths. Original games always
        # pair a strong list with a weak one.
        scores = {}
        for j, (c, r) in enumerate(original[0]['pairs'][:430]):
            scores[signature(c)] = j // 2 % 2
            scores[signature(r)] = 1 - j // 2 % 2
        raw = encode(doc) + b'\n'
        with patch.object(pairing, 'RATINGS_SHA', sha256(encode(ratings, sort=True)).hexdigest()), \
                patch.object(matching, 'SCORES_SHA', sha256(encode(sorted(scores.items()))).hexdigest()):
            schedules, fixed = matching.candidates(raw, ratings, scores)
            self.assertEqual((schedules, fixed), matching.candidates(raw, ratings, scores))
            self.assertEqual(schedules['identity'], schedules['e492'])  # Opening covers every family.
            with self.assertRaisesRegex(ValueError, 'strengths'):
                matching.candidates(raw, ratings, dict(list(scores.items())[1:]))
        aligned = {}
        for name in ('cards', 'identity'):
            changed = json.loads(schedules[name])['rounds']
            moved = matching.check(original, changed, ratings, fixed)
            self.assertGreater(moved, 500)
            self.assertEqual(changed[0], original[0])
            for old, new in zip(original, changed, strict=True):
                self.assertEqual(old['pairs'][430:], new['pairs'][430:])
                eligible = {j for slots, _ in pairing.ranked_slots(old['seed'], old['pairs'], ratings)
                            for j in slots}
                self.assertTrue(all(a == b for j, (a, b) in enumerate(zip(old['pairs'], new['pairs']))
                                    if j not in eligible))
            aligned[name] = sum(scores[signature(c)] == scores[signature(r)]
                                for row in changed for c, r in row['pairs'][:430])
        self.assertGreater(aligned['cards'], aligned['identity'] + 150)

    def test_audit_rejects_swapping_across_formats_or_into_a_protected_slot(self):
        old = fixture()['rounds']
        ratings = dict.fromkeys(('c0', 'c1', 'r0', 'r1'), 500000)
        row = old[1]
        (standard, _), (opened, _) = pairing.ranked_slots(row['seed'], row['pairs'], ratings)
        a = standard[0]
        for b in (standard[1], opened[0]):
            new = json.loads(encode(old))
            pairs = new[1]['pairs']
            pairs[a][1], pairs[b][1] = pairs[b][1], pairs[a][1]
            fixed = {(1, a)} if b in standard else set()
            with self.assertRaises(ValueError):
                matching.check(old, new, ratings, fixed)


if __name__ == '__main__':
    unittest.main()
