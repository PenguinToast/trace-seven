"""Pairing diversity at fixed registrations, including repeated Runner slots."""
from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from matchup_rotation import deck, match, rebalance


def registration(identity, name, copies=2):
    return dict(identity=identity, name=name, cards={'y': 4-copies, 'x': copies})


class RotationTests(unittest.TestCase):
    def test_keep_every_list_when_a_duplicate_runner_has_only_one_opponent(self):
        corp = [registration(f'c{i}', str(i)) for i in range(4)]
        first, second, third = [registration(f'r{i}', str(i)) for i in range(3)]
        pairs = list(zip(corp, [first, first, second, third], strict=True))
        seen = {(deck(c), deck(first)) for c in corp[1:]} | {(deck(corp[0]), deck(second))}
        with self.assertRaises(ValueError):
            match(pairs, seen, 0)
        balanced = rebalance(pairs, seen)
        self.assertEqual([r for _, r in balanced], [first, third, second, third])
        self.assertEqual([c for c, _ in match(balanced, seen, 0)], corp)
        self.assertEqual(pairs[1][1], first)

    def test_augment_preserves_runner_multiplicity_and_anchors(self):
        # C0 can take either runner but C1 and C3 can only take R1.
        corp = [registration(f'c{i}', str(i)) for i in range(4)]
        run = [registration(f'r{i//2}', str(i)) for i in range(4)]
        pairs = list(zip(corp, run))
        prior = {(deck(corp[i]), deck(run[0])) for i in (1, 3)}
        outputs = []
        for anchor in (0, 1):
            seen = prior.copy()
            changed = match(pairs, seen, anchor)
            self.assertEqual([p[anchor] for p in changed], [p[anchor] for p in pairs])
            self.assertEqual(Counter(r['name'] for _, r in changed), Counter('0123'))
            self.assertEqual(len(seen - prior), 4)
            self.assertTrue(all(deck(r) == deck(run[2]) for c, r in changed if c in (corp[1], corp[3])))
            outputs.append(seen)
        self.assertEqual(outputs[0], outputs[1])

    def test_list_aliases_and_impossible_constraints(self):
        c = registration('a', 'first')
        r = registration('b', 'other')
        blocked = {(deck(c), deck(r))}
        alias = dict(c, name='new name', cards=dict(reversed(list(c['cards'].items()))))
        with self.assertRaisesRegex(ValueError, 'unseen'):
            match([(alias, r)], blocked, 1)
        self.assertEqual(len(blocked), 1)
        changed = registration('a', 'first', copies=1)
        self.assertEqual(match([(changed, r)], blocked, 0), [[changed, r]])
        self.assertEqual(len(blocked), 2)


if __name__ == '__main__':
    unittest.main()
