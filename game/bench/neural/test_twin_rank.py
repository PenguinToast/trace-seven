"""Invariants of the paired, actor-relative prediction screen."""
import json
import unittest

import numpy as np

from twin_rank import Data, decode, fit, score_seat, splits, summary


def records():
    def policy(n):
        return dict(teacher_free=True, sha256=str(n), games=n)
    pairs = []
    for i, seat in enumerate(('runner', 'corp', 'runner', 'corp')):
        pairs.append(dict(index=i, seat=seat, lag=i//2, lag_sha256=str(1+i//2),
                          corp='c', runner='r', winner='corp', alternate_winner='runner' if i<2 else 'corp',
                          selected=0 if i<3 else -1, alternate=1 if i<2 else 0 if i==2 else -1))
    metadata = dict(version=1, pairs=pairs, checkpoint=policy(3), opponents=[policy(1), policy(2)], width=2)
    return dict(metadata=np.asarray(json.dumps(metadata)), features=np.tile(np.eye(2), (3,1)),
                logits=np.tile(np.array([2.,-1.]), 3), kinds=np.ones(6), offsets=np.array([0,2,4,6,6]))


class PairedScreenTests(unittest.TestCase):
    def test_actor_signs_and_unchanged_denominator(self):
        _, seats = decode(records())
        np.testing.assert_array_equal(seats['corp'].y, [1,0])
        np.testing.assert_array_equal(seats['runner'].y, [-1,0])
        np.testing.assert_array_equal(seats['corp'].reached, [True,False])
        np.testing.assert_array_equal(seats['runner'].reached, [True,True])
        for seat in seats.values():
            np.testing.assert_array_equal(seat.changed, [True,False])
            np.testing.assert_array_equal(seat.gap, [3.,0.])
            np.testing.assert_array_equal(seat.x, [[1.,-1.],[0.,0.]])

    def test_reject_divergent_unchanged_game_and_mixed_lineage(self):
        for tamper in ('winner', 'seat', 'lag', 'ancestry'):
            archive = records()
            meta = json.loads(archive['metadata'].item())
            if tamper == 'ancestry':
                meta['opponents'][0]['teacher_free'] = False
            else:
                meta['pairs'][2][tamper] = dict(winner='runner', seat='unknown', lag=0)[tamper]
            archive['metadata'] = np.asarray(json.dumps(meta))
            with self.assertRaises(ValueError):
                decode(archive)

    def test_reranking_against_sampled_draw_keeps_ties_duplicates_and_misses(self):
        # Both rankers lose on pair 0. A switch on pair 5 leaves the winner
        # unchanged. The final two pairs repeat the draw and miss the turn.
        idx = np.arange(8)
        y = np.array([1, -1, 1, -1, 1, 0, 0, 0])
        gap = np.array([-1, 1, -1, 1, 0, -1, 0, 0])
        score = np.array([-1, -1, 0, -1, 0, -1, 0, 0])
        data = Data(idx % 4, idx // 4, idx < 7, idx < 6, gap, gap[:, None], y)
        r = summary(data, gap, score, idx >= 0)
        self.assertEqual((r['winner_flips'], r['winner_flip_pct']), (5, 62.5))
        self.assertEqual(r['policy_vs_sampled'], dict(switches=3, winner_flips=2, winner_flip_pct=25.,
                                                     gains=0, losses=2, paired_pp=-25.))
        self.assertEqual(r['fit_vs_sampled'], dict(switches=4, winner_flips=3, winner_flip_pct=37.5,
                                                  gains=2, losses=1, paired_pp=12.5))
        self.assertEqual(r['fit_vs_policy'], dict(switches=3, winner_flips=3, winner_flip_pct=37.5,
                                                 gains=3, losses=0, paired_pp=37.5))
        self.assertEqual(r['paired_pp'], r['fit_vs_sampled']['paired_pp'] - r['policy_vs_sampled']['paired_pp'])
        self.assertEqual(summary(data, gap, score, data.lag == 0)['fit_vs_sampled']['paired_pp'], 25.)

    def test_cross_fit_excludes_both_identity_pair_and_opponent(self):
        n = 64
        idx = np.arange(n)
        y = np.where(idx%2, 1, -1)
        s = Data(idx//2 % 4, idx//8 % 2, idx>=0, idx>=0, -y.astype(float), y[:,None].astype(float), y)
        covered = np.zeros(n)
        for train, test in splits(s):
            self.assertFalse(set(s.lag[train]).intersection(s.lag[test]))
            self.assertFalse(set(s.family[train]).intersection(s.family[test]))
            covered += test
            slope, beta = fit(s, train)
            # Reversing the order of either counterfactual must leave the
            # fitted action weight unchanged, including its regularizer.
            swapped = Data(s.family,s.lag,s.reached,s.changed,-s.gap,-s.x,-s.y)
            slope2, beta2 = fit(swapped, train)
            self.assertEqual(slope, slope2)
            np.testing.assert_array_equal(beta,beta2)
        np.testing.assert_array_equal(covered, np.ones(n))
        result = score_seat(s)
        self.assertTrue(result['investigate'])
        self.assertEqual(result['overall']['gains'], n)
        self.assertEqual(result['overall']['policy_correct'], 0)
