"""Mutation checks on the self-contained E391 training evidence."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lagged_proof import verify_rotation


def digest(value):
    return sha256(str(value).encode()).hexdigest()


INITIAL = digest('initial')
PRIOR = [digest(i) for i in range(9)]


def receipt(label='older', index=9, *, cuda=False):
    # Known assignments for seed 491 (8-game smoke), in original game order.
    roles = [None]*8
    corp, runner = {0: (6, 4), 8: (3, 7), 9: (6, 7)}[index]
    roles[corp], roles[runner] = 'corp', 'runner'
    version = index if label == 'control' else int(index == 9)
    rotation = dict(all_behavior_sha256=digest('all'), all_decisions=16,
                    roles_sha256=digest(json.dumps(roles, separators=(',', ':'))),
                    seats={k: dict(seats=7, rows=7, decisions=7, excluded=1) for k in ('corp', 'runner')},
                    rival_lag=0 if label == 'control' else 8, rival_version=version,
                    rival_sha256=PRIOR[version-1] if version else INITIAL)
    audit = dict(native_s=1., replayed=[1, 4], disputed=[4], verified=8, streamed=True,
                 recovery_s=.25, audit_s=.5)
    update = dict(iteration=index, teacher_free=True, rollout_sha256=digest('rollout'),
                  behavior_sha256=digest('kept'), rotation=rotation, forced_passes=0,
                  games=8, corp_wins=3, decisions=14, decisions_per_second=7.)
    padding = {k: dict(live=n, allocated=16*n, multiple=16.)
               for k, n in (('board', 140), ('steps', 14), ('actions', 28))}
    epoch = dict(ppo=dict(steps=14, choices=14, policy_loss=-.0002, value_mse=.02, entropy=.5,
                          change_loss=.03, clip_fraction=0., behavior_kl=.00001, padding=padding))
    graphs = [dict(graphs=3, oom=1, replays=100, dynamic=5, peak_MiB=993)] if cuda else []
    clock = dict(total_s=7., decisions_s=2., games_s=8/7, rollout_s=2., credit_s=1., staging_s=1.,
                 epochs_s=[1., 1.], save_s=1., driver_cpu_s=8., effective_lr=3e-6,
                 ppo_no_prefill=True, peak_MiB=2000 if cuda else 0)
    return [audit, *graphs, update, epoch, deepcopy(epoch), clock]


class LaggedProofTest(unittest.TestCase):
    def test_initial_lag_boundary_and_same_arm_ancestry(self):
        for label, opponents in (('control', (INITIAL, PRIOR[7], PRIOR[8])),
                                 ('older', (INITIAL, INITIAL, PRIOR[0]))):
            for i, opponent in zip((0, 8, 9), opponents, strict=True):
                log = receipt(label, i, cuda=i == 9)
                original = deepcopy(log)
                args = label, i, 491, 8, INITIAL, PRIOR[:i]
                result = verify_rotation(*args, log)
                self.assertEqual(log, original)
                self.assertEqual(result, dict(decisions=14, all_decisions=16, rows=14,
                    roles_sha256=log[-4]['rotation']['roles_sha256'], rollout_sha256=digest('rollout'),
                    behavior_sha256=digest('kept'), all_behavior_sha256=digest('all'),
                    rival_sha256=opponent))
                with self.assertRaises(ValueError):
                    verify_rotation(label, i, 493, 8, INITIAL, PRIOR[:i], log)
                with self.assertRaises(ValueError):
                    verify_rotation(label, i, 491, 8, digest('foreign'), [digest('foreign')]*i, log)

    def test_reject_forged_summary_and_invalid_learner_population(self):
        args = 'older', 9, 491, 8, INITIAL, PRIOR
        for path, bad in (
                ((0, 'streamed'), 1), ((0, 'verified'), 7), ((0, 'disputed'), [2]),
                ((0, 'replayed'), [1, 1, 4]), ((0, 'native_s'), float('nan')),
                ((1, 'iteration'), 8), ((1, 'teacher_free'), False), ((1, 'corp_wins'), 9),
                ((1, 'rollout_sha256'), 'x'*64), ((1, 'behavior_sha256'), digest('all')),
                ((1, 'rotation', 'rival_lag'), 0), ((1, 'rotation', 'rival_version'), True),
                ((1, 'rotation', 'rival_sha256'), PRIOR[-1]), ((1, 'rotation', 'all_decisions'), 17),
                ((1, 'rotation', 'seats', 'runner', 'seats'), 8),
                ((1, 'rotation', 'seats', 'corp', 'excluded'), False),
                ((2, 'ppo', 'choices'), 16), ((3, 'ppo', 'steps'), 16),
                ((2, 'ppo', 'value_mse'), float('inf')), ((3, 'ppo', 'change_loss'), -1),
                ((3, 'ppo', 'clip_fraction'), 1.1), ((2, 'ppo', 'policy_loss'), False),
                ((3, 'ppo', 'padding', 'actions'), dict(live=30, allocated=480, multiple=16.)),
                ((4, 'effective_lr'), 1e-5), ((4, 'ppo_no_prefill'), False), ((4, 'total_s'), 8),
                ((4, 'epochs_s'), [2., 0.]), ((4, 'peak_MiB'), 1)):
            log = receipt()
            field = log
            for key in path[:-1]:
                field = field[key]
            field[path[-1]] = bad
            with self.subTest(path=path), self.assertRaises(ValueError):
                verify_rotation(*args, log)

    def test_reject_invalid_log_structure_and_device_evidence(self):
        log = receipt(cuda=True)
        for changed in (log[:2]+log[3:], log[:-2]+log[-1:], log[:1]+log[2:],
                        log+[log[-1]], [log[0], dict(log[1], dynamic=-1), *log[2:]],
                        [*log[:-1], dict(log[-1], early_credit_s=0.)]):
            with self.assertRaises(ValueError):
                verify_rotation('older', 9, 491, 8, INITIAL, PRIOR, changed)


if __name__ == '__main__':
    unittest.main()
