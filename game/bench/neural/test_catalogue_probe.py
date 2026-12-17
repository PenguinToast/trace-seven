"""CPU checks for disjoint audited deals and paired multi-turn drift."""
from copy import deepcopy
import json
import math
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalogue_probe as probe
from model import batch_rows
from test_belief_loss import learner, seat


class CatalogueProbeTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(2)

    def test_split_rejects_reused_decks_under_new_names_and_changes_rng_namespace(self):
        def pair(c, r):
            return [dict(identity=i, cards=dict(a=1, b=2)) for i in (c, r)]
        pairs = [pair('c', 'r'), pair('c', 'r2'), pair('c2', 'r'), pair('c3', 'r3'),
                 pair('c4', 'r3'), pair('c5', 'r5')]
        pairs[1][0].update(name='duplicate', cards=dict(b=2, a=1))
        schedule = dict(seed='fit', parallel=4, games=6, pairs=pairs)
        saved = deepcopy(schedule)
        ids, held = probe.holdout(schedule, 1, 2)
        self.assertEqual(ids, [3, 5])
        self.assertNotEqual(held['seed'], schedule['seed'])
        self.assertEqual(held['pairs'], [pairs[3], pairs[5]])
        self.assertEqual(schedule, saved)
        with self.assertRaises(ValueError):
            probe.holdout(schedule, 1, 3)
        with self.assertRaises(ValueError):
            probe.holdout(dict(schedule, ordinals=[0, 1]), 1, 1)

    def test_only_voluntary_policy_rows_and_explicit_tie_margin(self):
        p = torch.tensor([[.5, .5, 0.], [.9, .1, 0.]], dtype=torch.float64)
        q = torch.tensor([[.49, .51, 0.], [.1, .9, 0.]], dtype=torch.float64)
        stats = probe.differences((p.log(), torch.zeros(3)), (q.log(), torch.tensor([0., 0., 1.])))
        result = probe.summarize({k: [v] for k, v in stats.items()})
        self.assertEqual(result['choices'], 2)
        self.assertEqual(result['argmax_changes'], 2)
        self.assertEqual(result['changes_outside_1pp'], 1)
        self.assertEqual(result['reference_ties'], 1)
        self.assertAlmostEqual(result['mean_kl'], (.5*math.log(.25/(.49*.51)) + .8*math.log(9.))/2)
        self.assertAlmostEqual(result['mean_tv'], .405)
        self.assertAlmostEqual(result['value_rmse'], math.sqrt(1/3))

    def test_each_model_carries_own_memory_and_drops_only_expired_seats(self):
        net, _ = learner()
        changed = deepcopy(net)
        with torch.no_grad():
            changed.history.bias_ih_l0.add_(2.)
        seqs = [seat(1), seat(1)]
        seqs[0].rows = seqs[0].rows[:1]
        for s in seqs:
            s.behavior = None
            for row in s.rows:
                row[2:4] = [-1, -1]  # Answer and winner cannot drive predictions.
        models = dict(anchor=net, embedding=changed)
        chunks = list(probe.histories(models, seqs, 2, 4))
        self.assertEqual([len(c['anchor'][1]) for c in chunks], [3, 2, 1])
        # The longer seat stays at index zero. Compare all five values with
        # an uninterrupted GRU pass, including the solitary fourth menu.
        for name, m in models.items():
            with torch.inference_mode():
                _, expected, *_ = m(*batch_rows(seqs[1].rows, m.device, m.spec),
                                    torch.zeros(1, m.width), compute_belief=False)
            actual = torch.cat([c[name][1][:2] for c in chunks])
            torch.testing.assert_close(actual.float(), expected, atol=2e-6, rtol=2e-6)
        self.assertFalse(torch.equal(chunks[-1]['anchor'][1], chunks[-1]['embedding'][1]))

    def test_real_ppo_repeats_and_short_final_block_per_seat(self):
        args = SimpleNamespace(length=3, batch=6, seed=17, epochs=1, belief_mode='none',
                               entropy=.003, kl_penalty=.2, bucket=True)
        data = (*learner(), [seat(0), seat(1)], args)
        with patch.object(probe, 'emit') as emit:
            models = probe.paired(data, 1)
        self.assertTrue(emit.call_args.kwargs['exact_between_modes'])
        held = [seat(0), seat(1)]
        for s in held:
            s.rows[-1][6] = 2
        results = probe.compare(models, held, 3, 6)
        json.dumps(results, allow_nan=False)
        for name in ('corp', 'runner'):
            self.assertEqual(results[name]['multi_turn'], 1)
            summary = results[name]['dense_to_embedding']
            self.assertEqual((summary['choices'], summary['rows']), (4, 5))
            self.assertEqual(summary['mean_kl'], 0.)
            self.assertGreater(results[name]['anchor_to_dense']['max_abs_value'], 0.)
        with self.assertRaises(ValueError):
            probe.compare(models, [held[1], held[0]], 3, 6)

    def test_different_minibatches_or_warm_drift_invalidates_comparison(self):
        data = (*learner(), [], None)
        result = dict(batches_sha256='same', state_sha256='final', metrics=[], seconds=1)
        for field, calls in [('batches_sha256', 2), ('state_sha256', 3), ('metrics', 3)]:
            sequence = [(None, result)]*(calls-1) + [(None, dict(result, **{field: 'other'}))]
            with patch.object(probe, 'train', side_effect=sequence), patch.object(probe, 'emit'):
                with self.assertRaises(RuntimeError):
                    probe.paired(data, 1)


if __name__ == '__main__':
    unittest.main()
