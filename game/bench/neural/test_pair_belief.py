"""Independent enumeration of search draws and location-level Brier losses."""
from dataclasses import replace
import hashlib
import itertools
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calibrate_search import AGENDA_ZONES, Means, brier
from generative import group, slices
from pair_belief import kernels, marginal, objective, pairs, risks, targets
from test_generative import example


def position(age=0):
    data = example(age)
    data['alternatives'].append(data['alternatives'][0])  # another independent match
    return group(data)


class TestPairBelief(unittest.TestCase):
    def test_two_draw_fit_cannot_be_reused_as_a_single_draw_scorer(self):
        import train
        with tempfile.TemporaryDirectory() as root, patch.object(train, 'reference_hash', return_value='test'):
            checkpoint, generator = Path(root)/'actor.pt', Path(root)/'model.json'
            torch.save(dict(metadata=dict(teacher_free=True)), checkpoint)
            ancestry = dict(teacher_free=True, proposals=8,
                            checkpoint=hashlib.sha256(checkpoint.read_bytes()).hexdigest())
            generator.write_text(json.dumps(dict(training=ancestry, draws=2)))
            args = SimpleNamespace(checkpoint=checkpoint, generator=generator, refine_worlds=1,
                                   binary=False, search=False, pool='dev', decks=None, control_cache=root,
                                   proposals=8, refine_limit=6, past=None)
            with self.assertRaisesRegex(ValueError, 'number of search draws'):
                train.fingerprints(args)
            args.refine_worlds = 2
            self.assertEqual(train.fingerprints(args)['refinement']['count'], 2)

    def test_ordered_draws_exclude_indices_and_retain_duplicate_worlds(self):
        weight = np.array([2., 4., 2.])
        p = np.zeros((3, 3))
        for i, j in itertools.permutations(range(3), 2):
            p[i, j] = weight[i] / 8 * weight[j] / (8 - weight[i])
        joint = pairs(torch.from_numpy(np.log(weight)))
        np.testing.assert_allclose(joint, p)
        np.testing.assert_allclose(marginal(joint), (p.sum(0) + p.sum(1)) / 2)
        torch.testing.assert_close(marginal(pairs(torch.zeros(8))), torch.full((8,), .125))

    def test_no_divide_by_zero_when_a_draw_is_effectively_certain(self):
        logits = torch.tensor([[1e4, 0., -1.]], requires_grad=True)
        loss = objective(logits, kernels([position()]))
        loss.backward()
        self.assertTrue(torch.isfinite(logits.grad).all())
        self.assertGreater(logits.grad[0, 1].abs().item(), 0)
        with self.assertRaises(ValueError):
            pairs(torch.ones(1))

    def test_multisets_pair_variance_and_game_weighting(self):
        a, b = position(), position(2)
        ice_only = replace(b, slots=b.slots[:1], assignments=b.assignments[:, :1])
        rows = [a, a, ice_only]
        logits = torch.tensor([[.1, -1., 0.], [1., -1., 0.], [.2, .5, .1]], dtype=torch.double)
        weights = pairs(logits)
        card, agenda = Means(), Means()
        # Enumerate all 50:50 estimators and compare with the closed form.
        indices = list(itertools.permutations(range(3), 2))
        estimators = np.array([.5 * (np.eye(3)[i] + np.eye(3)[j]) for i, j in indices])
        for row, joint in zip(rows, weights, strict=True):
            probs = np.array([joint[i, j] for i, j in indices])
            forecasts = np.vstack([probs @ estimators, estimators])
            matrices = iter(targets(row))
            for zone, ids in slices(row):
                scores = brier(row.assignments[:, ids], forecasts)
                for name, metric, values in zip(('card', 'agenda'), (card, agenda), scores, strict=True):
                    if name == 'agenda' and zone not in AGENDA_ZONES:
                        continue
                    z, _, m, kernel = next(matrices)
                    self.assertEqual((z, m), (zone, name))
                    mean, sampled = risks(joint.numpy(), kernel)
                    self.assertAlmostEqual(mean, values[0])
                    self.assertAlmostEqual(sampled, probs @ values[1:])
                    metric.add(row.game, values[0])
        self.assertAlmostEqual(objective(logits, kernels(rows)).item(),
                               card.games().mean() + agenda.games().mean(), places=6)
