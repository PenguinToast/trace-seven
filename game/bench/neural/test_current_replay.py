"""A new projection must consume the entire original game in both pass modes."""
from types import SimpleNamespace
import unittest

from current_replay import sealed


class CompleteReplay(unittest.TestCase):
    def test_no_retirement_extra_pass_or_same_length_substitution(self):
        for skip in (False, True):
            sim = SimpleNamespace(spec={'forced_passes': skip}, trace=[[0, 1], [2]], digests=['a', 'b'])
            old = [dict(deal=i, winner=s, steps=len(sim.trace[i]) + int(skip), passes=int(skip))
                   for i, s in enumerate(('corp', 'runner'))]
            ends = {i: dict(i=i, steps=r['steps'], winner=r['winner']) for i, r in enumerate(old)}
            if skip:
                for row in ends.values():
                    row['forced_passes'] = 1
            choices = [[0, 1], [2]]
            self.assertEqual(sealed(sim, choices, old, ends), list(ends.values()))
            for edit in (dict(winner=None), dict(steps=1 if skip else 3),
                         dict(winner='runner'), dict(forced_passes=2)):
                with self.subTest(skip=skip, edit=edit), self.assertRaises(ValueError):
                    sealed(sim, choices, old, {**ends, 0: {**ends[0], **edit}})
            for other in ([[1, 0], [2]], [[0], [2]], [[0, 1]], [[0, 1], [2, 1]]):
                with self.assertRaises(ValueError):
                    sealed(sim, other, old, ends)
