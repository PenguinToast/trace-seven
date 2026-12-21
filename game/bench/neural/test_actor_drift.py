"""E1094. Check exact coupling against the original actor's float32 sampler."""
from hashlib import sha256
from inspect import getsource
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_drift as drift
import arena


class Drift(unittest.TestCase):
    def test_every_cdf_boundary_matches_pinned_sampler(self):
        raw = getsource(arena._draws) + getsource(arena._sample)
        self.assertEqual(sha256(raw.encode()).hexdigest(), drift.SAMPLER)
        rng = np.random.default_rng(1094)
        logp = rng.uniform(-17, 0, size=(12, 17)).astype(np.float32)
        logp[:, -2:] = -np.inf
        logp[0, :3] = -400
        logp[1, 0] = 0
        logp[1, 1:] = -np.inf
        # Preserve the strided menu view of recorded hidden states.
        logp = np.pad(logp, ((0, 0), (0, 193)))[:, :17]
        for row, edges in zip(logp, drift.cuts(logp), strict=True):
            probes = np.unique(np.clip(np.r_[edges, edges-1], 0, drift.DRAWS-1))
            draws = probes.astype(np.float32)*np.float32(2.**-24)
            got = arena._sample(np.repeat(row[None], len(draws), axis=0), None, None, draws)
            np.testing.assert_array_equal(got, np.searchsorted(edges[1:], probes, side='right'))

    def test_coupling_can_exceed_tv_without_changing_the_top_choice(self):
        logp = np.log(np.array([[.25, .5, .25], [.125, .5, .375]], dtype=np.float32))
        summary, rows = drift.distributions(logp[:1], logp[1:])
        self.assertEqual(summary['changed'], 1)
        self.assertAlmostEqual(rows[0]['tv'], .125, places=6)
        self.assertAlmostEqual(rows[0]['probability'], .25, places=6)
        draws = np.full(2, rows[0]['witness']/drift.DRAWS, dtype=np.float32)
        self.assertEqual(rows[0]['picks'], arena._sample(logp, None, None, draws))
        # A draw jumping across two actions is one disagreement.
        point = np.log(np.array([[1., 1e-35, 1e-35], [1e-35, 1e-35, 1.]], dtype=np.float32))
        summary, rows = drift.distributions(point[:1], point[1:])
        self.assertEqual(rows[0]['different_draws'], drift.DRAWS-1)

    def test_hidden_change_forced_move_and_small_logit_shift(self):
        actions = torch.zeros((4, 8, 36), dtype=torch.int32)
        actions[:2, :3, 1] = 1
        actions[2, 0, 1] = 1
        logits = torch.full((4, 8), -torch.inf)
        logits[:2, :3] = torch.tensor([2., 1., 0.])
        logits[2, 0] = 0.
        dense = logits, torch.zeros(4), torch.zeros(4, 6), torch.zeros(4, 192)
        compact = tuple(t.clone() for t in dense)
        compact[0][0, 1] += .03125
        compact[3][1, 0] = .001953125
        compact[0][2, 0] = -.03125
        scores = drift.scores(compact, 3, 3, 1.)
        self.assertEqual(scores.shape, (3, 3))
        self.assertEqual(scores.strides[0], 4*(3+193))
        data = drift.drift((dense, compact), actions, 3, [0, 1, 0])
        self.assertEqual(data['voluntary'], 2)
        self.assertEqual(data['training']['changed'], 1)
        self.assertEqual(data['rows'][1]['seat'], 'runner')
        self.assertNotIn('training', data['rows'][1])
        self.assertNotIn('training', data['rows'][2])
        self.assertNotEqual(data['training']['mean_tv'], data['eval_temperature']['mean_tv'])
        self.assertEqual(drift.drift((dense, dense), actions, 3, [0, 1, 0])['rows'], {})


if __name__ == '__main__':
    unittest.main()
