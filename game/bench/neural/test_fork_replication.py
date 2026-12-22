"""Protect shared policy identity, registration clustering and unique controls."""
from copy import deepcopy
import unittest

import numpy as np

import fork_replication as r
import test_fork_strength as base


class ReplicationScoreTest(unittest.TestCase):
    def test_replicate_only_change_halves_interval_and_control_counts_once(self):
        a = np.tile([0, 1], (4, 72)).astype(float)[..., None]
        b = 1.-a
        trials = [dict(parent=b, hard_control=a, ordinary=b, single=b, paired=p) for p in (a, b)]
        score = r.folds(*trials, np.eye(144), 240)
        k = 'paired_minus_single'
        self.assertEqual(score['pooled_totals']['hard_control'], dict(wins=288, n=576))
        self.assertEqual(score['pooled_totals']['paired'], dict(wins=576, n=1152))
        self.assertEqual(score['redraw'][k]['pp'], 0.)
        self.assertIsNone(score['redraw'][k]['paired95'])
        self.assertEqual(score['pooled'][k]['family95'], [-50., 50.])
        np.testing.assert_allclose(score['pooled'][k]['paired95'],
                                   np.asarray(score['original'][k]['paired95'])/2)
        trials[0]['hard_control'] = a.copy()
        trials[0]['hard_control'][1, 3, 0] = 0
        with self.assertRaisesRegex(ValueError, 'control'):
            r.folds(*trials, np.eye(144), 240)

    def test_sign_change_and_preserved_families(self):
        a = np.tile([0, 1], (4, 72)).astype(float)[..., None]
        b = 1.-a
        second = dict(parent=a, hard_control=a, ordinary=b)
        trial = dict(parent=b, hard_control=a, ordinary=a)
        report = r.folds(trial, second, np.eye(144), 240)
        self.assertEqual(report['pooled']['ordinary_minus_parent']['family95'], [0., 0.])
        self.assertIsNone(report['pooled']['ordinary_minus_parent']['paired95'])
        self.assertEqual(report['shift']['ordinary_minus_parent']['family95'], [-200., 200.])

    def test_different_model_or_incomplete_crossover_fails(self):
        first, _, _ = base.fields()
        partial = dict(parent=first)
        a = r.join(partial)
        b = deepcopy(a)
        next(iter(next(iter(b['parent'].values())).values()))['sha'] = 'changed'
        with self.assertRaisesRegex(ValueError, 'checkpoints'):
            r.compare(a, b)
        with self.assertRaisesRegex(ValueError, 'arms'):
            r.join(dict(parent=first, ordinary=first, wave0=first))


if __name__ == '__main__':
    unittest.main()
