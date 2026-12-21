"""The E1157 weighting belongs to one game's voluntary Runner rows only."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_gradient as study


def sequence(side):
    return SimpleNamespace(rows=[(0, menu, 0, 0, side) for menu in [2, 1, 4]*8],
                           advantages=np.arange(1., 25), returns=np.ones(24))


class WeightProjection(unittest.TestCase):
    def test_keep_game_assignment_across_scrambled_segments(self):
        a, b, corp = sequence(1), sequence(1), sequence(0)
        blocks = [[(b, 0), (a, 16), (corp, 0)], [(a, 0), (b, 16)]]
        mapping = {id(a): 1.25, id(b): .5}
        rows = study.map_rows(blocks, mapping)
        self.assertEqual(len(rows), 32)
        out = study.step.reweight(blocks, rows)
        self.assertIs(out[0][2][0], corp)
        self.assertIs(out[1][0][0], out[0][1][0])
        for j, old in enumerate((b, a)):
            seq = out[0][j][0]
            for k, (_, menu, *_) in enumerate(seq.rows):
                self.assertEqual(seq.advantages[k], (k+1)*(mapping[id(old)] if menu > 1 else 1.))
            np.testing.assert_array_equal(old.advantages, np.arange(1., 25.))
            np.testing.assert_array_equal(seq.returns, old.returns)

    def test_missing_duplicate_or_excess_weight_is_rejected(self):
        seq = sequence(1)
        for weight in (.45, 1.55, float('nan')):
            with self.assertRaisesRegex(ValueError, 'exposure'):
                study.map_rows([[(seq, 0)]], {id(seq): weight})
        with self.assertRaises(KeyError):
            study.map_rows([[(seq, 0)]], {})
        with self.assertRaisesRegex(ValueError, 'exposure'):
            study.map_rows([[(seq, 0)], [(seq, 0)]], {id(seq): 1.})

    def test_unequal_row_counts_and_kl_support(self):
        data = []
        for job, parent, age in (
            ('age-a', 'cfd03d6051d967bf1295de771451abbeb4cadf006c5f21e38e60531b2426c442', 715162),
            ('age-b', 'e140970acc91e7e1395b43edc1701eb02360340f9ba6710ef28693f621c055d5', 706976)):
            records = [dict(job=job, design=study.frozen.PIN, parent=parent, adam_steps=age)]
            for i in range(2):
                fit = {arm: dict(steps=12, decisions=1000, clipped=0)
                       for arm in ('ordinary', 'weighted', 'shuffle')}
                records.append(dict(fold=i, games=72, fit=fit))
                for role in ('corp', 'runner'):
                    run = dict(choices_micro=[2*i, -i], kl_ratio=1)
                    values = dict(raw=run, matched=run)
                    records.append(dict(role=role, fold=i, games=20, rows=100+200*i,
                                        weighted=values, shuffle=values, ordinary=dict(choices_micro=[1, 0])))
            data.append(records)
        result = study.aggregate(data)
        self.assertEqual(result['runner']['decisions'], 800)
        self.assertEqual(result['corp']['weighted_matched']['change'], [.5, -.75])
        data[1][-1]['weighted']['matched']['kl_ratio'] = 1.02
        with self.assertRaisesRegex(ValueError, 'unpaired'):
            study.aggregate(data)


if __name__ == '__main__':
    unittest.main()
