"""E932. Keep source predictions independent of held-out results and target identity pairs."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import identity_transfer as study
from scorecard import Deal, FINAL


def grid(positive):
    rows = {}
    for i in range(4):
        for j in range(4):
            k = study.Registration((i//2, j//2), (i, j))
            g = rows[k] = Deal(k.identities, k.lists, ())
            for rival in FINAL:
                for a, b in (('net', rival), (rival, 'net')):
                    g.winners[a, b] = 'corp' if (a == 'net') == positive else 'runner'
                g.winners['hard', rival] = g.winners[rival, 'hard'] = 'corp'
    return rows


class Transfer(unittest.TestCase):
    def test_identity_cannot_see_same_list_or_opposing_identity(self):
        scores = {key: 0 for key in grid(True)}
        target = next(iter(scores))
        for side, seat in enumerate(('corp', 'runner')):
            for k in scores:
                scores[k] = -3 if k.identities[1-side] == 0 or k.lists[side] == 0 else 1
            self.assertEqual(study.select(scores, target, seat, False), (1, 1, 2))
            self.assertEqual(study.select(scores, target, seat, True), (-1, 0, 2))
            with self.assertRaisesRegex(ValueError, 'separate source'):
                study.select({target: 1}, target, seat, False)

    def test_hard_never_drives_selection(self):
        a, b = grid(True), grid(False)
        for seat in ('corp', 'runner'):
            self.assertEqual(set(study.source_scores(a, b, seat).values()), {3})
        for key in a:
            for g in (a[key], b[key]):
                del g.winners['hard', 'net'], g.winners['net', 'hard']
        self.assertEqual(set(study.source_scores(a, b, 'runner').values()), {3})

    def test_policy_pairing_and_ties(self):
        a, b = grid(True), grid(False)
        def pair(i, games):
            return dict(rate=i, parent=i, sha=i, games=games)
        old = [[pair(0, a), pair(1, b)] for _ in range(2)]
        now = [[dict(v) for v in row] for row in old]
        for seat in ('corp', 'runner'):
            for exact in (True, False):
                pairs = study.paired_grids(old, now, 0)
                estimate = study.measure(pairs, seat, exact)['effects']['transfer']
                self.assertEqual(estimate['local']['pp'], 50)
                self.assertEqual(estimate['local_minus_global']['pp'], 0)
                self.assertEqual(estimate['discordant'], 96)
        old[1][0]['games'] = b
        estimate = study.measure(study.paired_grids(old, now, 0), 'runner', False)
        self.assertEqual(estimate['effects']['hard']['local']['pp'], 25)
        self.assertEqual(estimate['by_grid'][1]['ties'], 16)
        now[1][0]['parent'] = 22
        with self.assertRaisesRegex(ValueError, 'Changed learner'):
            study.paired_grids(old, now, 0)


if __name__ == '__main__':
    unittest.main()
