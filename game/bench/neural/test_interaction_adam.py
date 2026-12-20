"""CPU-only warm extension and exact AdamW continuation."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from interaction_adam import append_interaction


class Toy(nn.Module):
    def __init__(self, interaction_gain=None):
        super().__init__()
        self.config = dict(width=4)
        self.width = 4
        self.policy = nn.Linear(4, 2)
        self.belief = nn.Linear(4, 1)
        self.interaction = None
        if interaction_gain is not None:
            self.enable_interaction(interaction_gain)

    def enable_interaction(self, gain):
        self.interaction = nn.Linear(self.width, 2, bias=False)
        nn.init.zeros_(self.interaction.weight)
        self.config['interaction_gain'] = gain

    def forward(self, x):
        logits = self.policy(x)
        if self.interaction is not None:
            logits = logits + self.config['interaction_gain'] * self.interaction(x.square())
        return logits


class InteractionAdam(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(838)
        self.model = Toy()
        self.opt = torch.optim.AdamW(self.model.parameters(), lr=3e-6)
        self.x = torch.arange(12, dtype=torch.float32).view(3, 4)/10
        for _ in range(3):
            self.update(self.model, self.opt)

    def update(self, model, opt):
        opt.zero_grad(set_to_none=True)
        model(self.x).square().sum().backward()
        opt.step()

    def test_zero_change_preserves_parent_state_age_and_rng(self):
        state = deepcopy(self.opt.state_dict())
        logits = self.model(self.x).detach()
        rng = torch.get_rng_state()
        original = list(self.model.parameters())
        slots = list(self.opt.state.items())
        append_interaction(self.model, self.opt, .5)
        self.assertTrue(torch.equal(torch.get_rng_state(), rng))
        self.assertTrue(torch.equal(self.model(self.x), logits))
        weight = self.model.interaction.weight
        self.assertEqual([id(p) for p in self.opt.param_groups[0]['params']],
                         [id(p) for p in [*original, weight]])
        self.assertEqual(len(self.opt.param_groups), 1)
        for p, slot in slots:
            self.assertIs(self.opt.state[p], slot)
            i = next(i for i, q in enumerate(original) if p is q)
            for key in slot:
                self.assertTrue(torch.equal(slot[key], state['state'][i][key]))
        extra = self.opt.state[weight]
        self.assertEqual(extra['step'].item(), 3)
        self.assertTrue(all(extra['step'].data_ptr() != s['step'].data_ptr() for _, s in slots))
        for key in ('exp_avg', 'exp_avg_sq'):
            self.assertTrue(torch.equal(extra[key], torch.zeros_like(weight)))
        self.assertNotEqual(extra['exp_avg'].data_ptr(), extra['exp_avg_sq'].data_ptr())
        with self.assertRaises(ValueError):
            append_interaction(self.model, self.opt, .5)

    def test_resume_matches_uninterrupted_update_and_step_age(self):
        append_interaction(self.model, self.opt, .5)
        self.update(self.model, self.opt)
        self.assertGreater(self.model.interaction.weight.count_nonzero().item(), 0)
        resumed = Toy(self.model.config['interaction_gain'])
        resumed.load_state_dict(self.model.state_dict(), strict=True)
        opt = torch.optim.AdamW(resumed.parameters(), lr=3e-6)
        opt.load_state_dict(deepcopy(self.opt.state_dict()))
        self.update(self.model, self.opt)
        self.update(resumed, opt)
        for p, q in zip(self.model.parameters(), resumed.parameters(), strict=True):
            self.assertTrue(torch.equal(p, q))
            if p in self.opt.state:
                self.assertEqual(self.opt.state[p]['step'].item(), 5)
                for key, value in self.opt.state[p].items():
                    self.assertTrue(torch.equal(value, opt.state[q][key]))

    def test_invalid_age_order_and_missing_state_rejected_before_extension(self):
        params = self.opt.param_groups[0]['params']
        params.reverse()
        with self.assertRaisesRegex(ValueError, 'order'):
            append_interaction(self.model, self.opt, .5)
        params.reverse()
        self.opt.state[params[0]]['step'].add_(1)
        with self.assertRaisesRegex(ValueError, 'age'):
            append_interaction(self.model, self.opt, .5)
        del self.opt.state[params[0]]
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            append_interaction(self.model, self.opt, .5)
        self.assertIsNone(self.model.interaction)

    def test_wrong_gain_or_nonzero_initialization_cannot_enter_optimizer(self):
        for gain in (0., -1., 1, True, float('nan'), float('inf')):
            with self.assertRaises(ValueError):
                append_interaction(self.model, self.opt, gain)
        enable = self.model.enable_interaction

        def invalid(gain):
            enable(gain)
            nn.init.ones_(self.model.interaction.weight)

        self.model.enable_interaction = invalid
        with self.assertRaisesRegex(ValueError, 'zero interaction'):
            append_interaction(self.model, self.opt, .5)
        self.assertNotIn(self.model.interaction.weight, self.opt.state)
        self.assertEqual(len(self.opt.param_groups[0]['params']), 4)


if __name__ == '__main__':
    unittest.main()
