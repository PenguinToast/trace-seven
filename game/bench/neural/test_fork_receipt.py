"""Check treatment isolation and complete accounting on both launch waves."""
from copy import deepcopy
import unittest

import fork_receipt as verify


def sample(*, wave=0):
    update = dict(games=432, decisions=192456, iteration=1)
    stage = dict(rows=200, actor_s=1., verify_s=2.)
    cost = dict(ordinary=[3], retired={'7': 12}, disputed={'15': 37}, replayed=[3, 7, 15],
                native=dict(stage, rows=23000), reference=stage)
    proof = dict(learner='traverse-a/lane0', mode='paired', wave=wave, pin=verify.PIN,
                 games=432, roots=422, rows=202513, history_s=.5,
                 openings='a'*64, common='b'*64, targets='c'*64,
                 cost=cost, alternatives=422, terminals=21, cuts='d'*64, seconds=6.7)
    if wave == 1:
        proof.update(mode='single', cuts=None, alternatives=0, terminals=0, cost=None)
    return [dict(verified=432, replayed=[3]), update, {}, {}, dict(planning=proof, staging_s=8., ordered_ppo={'observations': 202513})]


class ProofTest(unittest.TestCase):
    def test_recovered_costs_and_alternatives_belong_to_the_right_assignment(self):
        for wave in (0, 1):
            good = sample(wave=wave)
            verify.check(good, 'traverse-a', 'lane0', wave)
            for job, lane, arm in [('traverse-b', 'lane0', wave), ('traverse-a', 'lane1', wave),
                                   ('traverse-a', 'lane0', 1-wave)]:
                with self.assertRaises(ValueError):
                    verify.check(good, job, lane, arm)
            for fields in [dict(wave=bool(wave)), dict(seconds=float('nan')), dict(seconds=10.),
                           dict(targets=None), dict(roots=440), dict(alternatives=1),
                           dict(common=''), dict(rows=202514), dict(roots=0, alternatives=0, terminals=0)]:
                bad = deepcopy(good)
                bad[-1]['planning'].update(fields)
                with self.assertRaises(ValueError):
                    verify.check(bad, 'traverse-a', 'lane0', wave)

    def test_first_batch_requires_original_actions_and_behavior_in_both_waves(self):
        for wave in (0, 1):
            row = sample(wave=wave)
            n, rollout, behavior = verify.INITIAL['traverse-a/lane0']
            row[-4].update(iteration=0, decisions=n, behavior_sha256=behavior, rollout_sha256=rollout)
            verify.check(row, 'traverse-a', 'lane0', wave)
            for key, value in [('decisions', n+1), ('behavior_sha256', rollout), ('rollout_sha256', behavior)]:
                other = deepcopy(row)
                other[-4][key] = value
                with self.assertRaisesRegex(ValueError, 'Unmatched first'):
                    verify.check(other, 'traverse-a', 'lane0', wave)

    def test_no_omitted_duplicate_or_unverified_replacement(self):
        for fields in [dict(replayed=[3, 15]), dict(replayed=[3, 7, 7, 15]),
                       dict(ordinary=[4], replayed=[4, 7, 15]), dict(disputed={'7': 3}, replayed=[3, 7]),
                       dict(retired={'7': False}), dict(reference=None), dict(native=dict(
                           rows=0, actor_s=0., verify_s=0.))]:
            bad = sample()
            bad[-1]['planning']['cost'].update(fields)
            with self.assertRaises(ValueError):
                verify.check(bad, 'traverse-a', 'lane0', 0)


if __name__ == '__main__':
    unittest.main()
