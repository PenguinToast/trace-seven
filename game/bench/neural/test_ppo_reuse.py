"""Retained CUDA graphs must be scoped to one unchanged learner and slot set."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_graph as encoder
from ppo_reuse import Bank
from test_encoder_pack import fixture


class BankTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        self.model, _, _ = fixture()
        self.model.configure_indexing('padding')
        self.opt = torch.optim.AdamW(self.model.parameters(), lr=3e-6)
        self.cfg = SimpleNamespace(entropy=.003, kl_penalty=.2, queued_ppo=True, bucket=True,
                                   length=16, batch=1024, bf16=False)
        self.bank = Bank(self.model, self.opt, self.cfg, bounds=(32, 2, 5, 2, 0, 40))

    def guard(self):
        self.bank.guard(self.model, self.opt, self.cfg)

    def plan(self):
        return SimpleNamespace(args=self.cfg, capture=True, graphs={}, layout=SimpleNamespace(cache=object()),
                               hits=0, tail=0, setup_s=0.)

    def test_weights_can_change_but_the_captured_addresses_cannot(self):
        with torch.no_grad():
            self.model.queries.add_(.01)
        self.guard()
        self.model.queries.data = self.model.queries.detach().clone()
        with self.assertRaisesRegex(ValueError, 'learner'):
            self.guard()

    def test_reject_replaced_table_view_even_if_canonical_storage_is_kept(self):
        self.bank.slots.cache.states = self.bank.slots.cache.states.clone()
        with self.assertRaisesRegex(ValueError, 'storage'):
            self.guard()

    def test_reject_replaced_optimizer_or_objective(self):
        with self.assertRaisesRegex(ValueError, 'learner'):
            self.bank.guard(self.model, torch.optim.AdamW(self.model.parameters()), self.cfg)
        self.cfg.reference_kl = True
        with self.assertRaisesRegex(ValueError, 'objective'):
            self.guard()

    def stage(self, fits, captures):
        shape = encoder.CAPACITIES[0]
        plan = self.plan()

        def construct(model, opt, data, blocks, args, indices):
            captures.append(data.layout)
            return SimpleNamespace(data=data, indices=indices, params=list(model.parameters()),
                                   grads=[torch.ones(3), None], metrics=torch.zeros(13))

        with (patch.object(encoder, 'Replay', construct),
              patch.object(self.bank.slots, 'fill', return_value=fits),
              self.bank.bind(plan, self.model, self.opt)):
            if shape not in plan.graphs:
                batch = encoder.Batch(plan.layout, torch.arange(64), shape)
                plan.graphs[shape] = encoder.Replay(self.model, self.opt, batch, [], self.cfg, torch.ones(8))
                plan.setup_s = .1
            graph = plan.graphs[shape]
            plan.hits += 1
        return graph

    def test_overflow_uses_fresh_graph_then_returns_to_original_addresses(self):
        captures = []
        original = self.stage(True, captures)
        self.assertIs(captures[0], self.bank.slots)
        dynamic = self.stage(False, captures)
        self.assertTrue(self.bank.last['overflow'])
        self.assertIsNot(original, dynamic)
        self.assertIsNot(captures[1], self.bank.slots)
        self.assertIs(self.stage(True, captures), original)
        self.assertEqual(len(captures), 2)
        self.assertEqual(self.bank.last['reused'], [encoder.CAPACITIES[0]])
        self.assertEqual(self.bank.last['new'], [])
        original.grads[0] = original.grads[0].clone()
        with self.assertRaisesRegex(ValueError, 'replay storage'):
            self.guard()

    def test_interrupted_update_cannot_reuse_captures(self):
        with self.assertRaisesRegex(RuntimeError, 'interrupted'):
            with (patch.object(self.bank.slots, 'fill', return_value=True),
                  self.bank.bind(self.plan(), self.model, self.opt)):
                raise RuntimeError('interrupted')
        with self.assertRaisesRegex(ValueError, 'healthy bank'):
            with self.bank.bind(self.plan(), self.model, self.opt):
                self.fail('Tainted bank was reused')


if __name__ == '__main__':
    unittest.main()
