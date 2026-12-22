import unittest
from types import SimpleNamespace

import numpy as np
import torch

from click_fit import aggregate, split
from click_fit_score import metrics
from visit_exposure import measure


def seat(k=1, repeat=2):
    rows = []
    for _ in range(repeat):
        x = np.zeros(52+33+72, np.int16)
        x[:9] = [1,2,0,0,k,1,3,2,0]
        x[18] = 2
        x[[85,121]] = [21,20]
        rows.append(x)
    return SimpleNamespace(rows=rows, result=1, behavior=[(0.,0.,None)]*repeat,
                           advantages=np.arange(1,repeat+1,dtype=np.float32))


class TestClickFit(unittest.TestCase):
    def test_split_disallows_shared_registration_even_with_a_new_name(self):
        decks = [[dict(side=s,identity=s,cards={str(i):3}) for s in ('corp','runner')]
                 for i in range(108)]
        decks[1][0] = dict(decks[0][0],name='copy')
        fit, held = split(decks)
        self.assertNotIn(1,fit)
        self.assertIn(2,fit)
        self.assertIn(0,held)

    def test_interaction_uses_second_advantage_and_one_game_weight(self):
        seq = seat()
        prior = torch.tensor([[.5,.5],[.5,.5]],dtype=torch.float64)
        after = torch.tensor([[.6,.4],[.4,.6]],dtype=torch.float64)
        table = np.zeros((1,6))
        aggregate([(seq,0)],prior.log(),after.log(),{id(seq):0},table)
        # Ratio changes +.2 and -.2. The product applies only to the second row.
        actual,kl = metrics(table)
        np.testing.assert_allclose(actual[0], [-140000.,-20000.,-100000.,0.], atol=1e-8)
        self.assertAlmostEqual(kl,-np.log(.96)/2)
        seq.rows[1][6] += 1
        table.fill(0.)
        aggregate([(seq,0)],prior.log(),after.log(),{id(seq):0},table)
        np.testing.assert_array_equal(table[:,4:],0.)

    def test_exposure_counts_first_trigger_once_per_game(self):
        counts,menus = measure([[seat(0,5).rows,seat(1,4).rows],[seat(0).rows,seat(1).rows]])
        self.assertEqual((counts['games'],counts['games_eligible']), (2,1))
        self.assertEqual((counts['corp_rows_eligible'],counts['runner_rows_eligible']), (2,1))
        self.assertEqual(menus,{'corp/20-21':1,'runner/20-21':1})


if __name__ == '__main__':
    unittest.main()
