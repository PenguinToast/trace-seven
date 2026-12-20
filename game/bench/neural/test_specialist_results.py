"""A specialist pair pays for each game once and trains each seat twice."""
from copy import deepcopy
import unittest

import torch

import specialist_results as checks


def training():
    pad = dict(steps=dict(live=1025, allocated=1040), board=dict(live=7500, allocated=10400),
               actions=dict(live=2300, allocated=3120))
    epoch = dict(steps=1025, choices=502, padding=pad, batches=2, entropy=.25, behavior_kl=.002,
                 value_mse=.03, clip_fraction=.12)
    encoder = dict(eligible=2, dynamic=2, captures=1, capture_host_s=.01, projected=15000,
                   dense=27040, readout=33280)
    return dict(encoder=encoder, seconds=.5, ppo=[epoch, deepcopy(epoch)])


class SpecialistResults(unittest.TestCase):
    def setUp(self):
        self.parents = dict(corp='a'*64, runner='b'*64)
        self.pair = dict(iteration=1, parents=self.parents.copy(), total_s=20.,
                         checkpoints=dict(corp='c'*64, runner='d'*64),
                         training={s: training() for s in checks.SEATS},
                         proof=dict(rows=dict(corp=2, runner=4), decisions=dict(corp=1, runner=3),
                                    behavior_sha256='e'*64, rollout_sha256='f'*64,
                                    by_seat=dict(corp='1'*64, runner='2'*64)))
        self.actions = [[1, 0], [2, 1, 3, 0]]
        self.check = dict(streamed=True, replayed=[1], disputed=[1], checked=[
            dict(deal=0, winner='corp', steps=6, passes=4, digest='3'*64),
            dict(deal=1, winner='runner', steps=5, passes=1, digest='4'*64)])

    def pair_audit(self):
        return checks.verify_pair(self.pair, 1, self.parents, dict(seed='joint', games=2), self.actions, self.check)

    def test_joint_receipt_uses_final_actions_and_both_seat_histories(self):
        self.assertEqual(self.pair_audit()['replayed'], [1])
        self.check['replayed'] = []
        with self.assertRaises(ValueError):
            self.pair_audit()
        self.check['replayed'] = [1]
        self.actions.reverse()
        with self.assertRaises(ValueError):
            self.pair_audit()
        self.actions.reverse()
        self.pair['proof']['rows']['runner'] = 6
        with self.assertRaises(ValueError):
            self.pair_audit()

    def test_optimizer_age_counts_the_partial_minibatch_in_both_passes(self):
        self.assertEqual(checks.passes(training(), 1025, 502), 4)
        for key in ('batches', 'choices', 'steps'):
            row = training()
            row['ppo'][1][key] -= 1
            with self.assertRaises(ValueError):
                checks.passes(row, 1025, 502)
        row = training()
        row['encoder']['dynamic'] -= 1
        with self.assertRaises(ValueError):
            checks.passes(row, 1025, 502)

    def test_restart_binds_both_parents_seat_and_joint_evidence(self):
        audit = self.pair_audit()
        cfg = dict(seed=1201)
        saved = dict(version=checks.VERSION, teacher_free=True, next_iteration=2, config=cfg,
                     initial_sha256=checks.source.HASHES['a'], workload_sha256=checks.source.PINS['a'],
                     device='cuda', bf16=True, audit=deepcopy(audit))
        meta = dict(specialist='runner', parents=self.parents.copy(), proof=deepcopy(self.pair['proof']),
                    games=2*checks.GAMES, profile='manual-compact-9-pass', resume=saved, teacher_free=True,
                    queued_ppo=True, shared_encoder=True, catalogue_padding=True, carry_adam=True, ppo_no_prefill=True)
        state = dict(metadata=meta, step=4, optimizer=dict(state={0: dict(step=torch.tensor(17.))}))
        def validate(side='runner', age=17):
            checks.verify_save(state, side, 1, 'a', self.pair, audit, cfg, age)
        validate()
        with self.assertRaises(ValueError):
            validate('corp')
        with self.assertRaises(ValueError):
            validate(age=18)
        for field, key in ((meta['parents'], 'corp'), (saved['audit'], 'rollout_sha256'),
                           (meta['proof']['by_seat'], 'runner')):
            original = field[key]
            field[key] = '0'*64
            with self.assertRaises(ValueError):
                validate()
            field[key] = original


if __name__ == '__main__':
    unittest.main()
