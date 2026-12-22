"""E1300. CPU checks for replayed option selection and two-level credit."""
import math
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_policy import Options, objective


def menus():
    # The first plan spans two main choices. Padding varies across menus.
    return dict(context=torch.tensor([[1., 0.], [0., 1.], [1., 1.]]),
                moves=torch.tensor([[[1., 0.], [0., 1.], [0., 0.]]] * 3),
                logits=torch.tensor([[0., 0., -math.inf], [0., 0., 0.], [0., 0., -math.inf]]),
                base_value=torch.tensor([.125, -.5, .75]), option=torch.tensor([3, 3, 1]),
                action=torch.tensor([0, 1, 1]), old_logp=torch.tensor([.5, 1/3, .5]).log(),
                advantage=torch.tensor([1., 2., -1.]), returns=torch.tensor([1., 1., -1.]),
                boundary=torch.tensor([True, False, True]),
                old_manager_logp=torch.tensor([.25, 1., .25]).log(),
                manager_advantage=torch.tensor([1., 0., -1.]),
                manager_returns=torch.tensor([1., 0., -1.]))


def predict(net, batch, option):
    return net(batch['context'], batch['moves'], batch['logits'], batch['base_value'], option)


class HierarchicalCredit(unittest.TestCase):
    def test_exact_parent_then_learned_specialization_with_pre_option_baseline(self):
        b = menus()
        rng = torch.get_rng_state()
        net = Options(width=2)
        self.assertTrue(torch.equal(torch.get_rng_state(), rng))
        for plan in range(4):
            logits, value, manager, baseline = predict(net, b, torch.full_like(b['option'], plan))
            self.assertTrue(torch.equal(logits, b['logits']))
            self.assertTrue(torch.equal(value, b['base_value']))
            self.assertTrue(torch.equal(manager, torch.zeros(3, 4)))
            self.assertTrue(torch.equal(baseline, b['base_value']))
        loss, stats = objective(net, b)
        self.assertEqual(stats['kl'], 0.)
        self.assertEqual(stats['manager_kl'], 0.)
        loss.backward()
        with torch.no_grad():
            for param in net.parameters():
                self.assertTrue(torch.isfinite(param.grad).all())
                param.add_(param.grad, alpha=-.1)
        # No action was taken under plan zero. Its change comes from the
        # generic executor, while the recorded plans also receive local credit.
        common = predict(net, b, torch.zeros_like(b['option']))
        learned = predict(net, b, b['option'])
        self.assertFalse(torch.equal(common[0], b['logits']))
        self.assertFalse(torch.equal(learned[0], common[0]))
        self.assertFalse(torch.equal(learned[1], common[1]))
        self.assertTrue(torch.equal(learned[2], common[2]))
        self.assertTrue(torch.equal(learned[2], net.manager(b['context'])))
        self.assertTrue(torch.equal(learned[3], common[3]))
        self.assertFalse(torch.equal(learned[3], b['base_value']))
        self.assertTrue(torch.equal(learned[0].isneginf(), b['logits'].isneginf()))

    def test_each_level_clips_and_averages_at_its_own_decision_rate(self):
        b = menus()
        # Ratios are (1.5, .5, .6) for execution and (.5, 1.5) for plans.
        # The two plan draws both move against the advantage, so neither
        # surrogate should be clipped even though both ratios are outside.
        b['old_logp'] = torch.tensor([1/3, 2/3, 5/6]).log()
        b['old_manager_logp'] = torch.tensor([.5, 1., 1/6]).log()
        loss, stats = objective(Options(2), b)
        executor = -(1.2 + .5*2 - .8) / 3
        manager = -(.5 - 1.5) / 2
        value = ((.125 - 1)**2 + (-.5 - 1)**2 + (.75 + 1)**2) / 3
        baseline = ((.125 - 1)**2 + (.75 + 1)**2) / 2
        entropy = (2*math.log(2) + math.log(3)) / 3
        expected = executor + manager + .25*(value + baseline) - .003*(entropy + math.log(4))
        self.assertAlmostEqual(loss.item(), expected, places=6)
        for prefix, ratios in [('', (1.5, .5, .6)), ('manager_', (.5, 1.5))]:
            self.assertEqual(stats[prefix+'count'], len(ratios))
            kl = sum(r - 1 - math.log(r) for r in ratios) / len(ratios)
            self.assertAlmostEqual(stats[prefix+'kl'].item(), kl, places=6)
        self.assertTrue(all(v.ndim == 0 and v.is_floating_point() and not v.requires_grad
                            for v in stats.values()))

    def test_block_inside_a_plan_trains_executor_without_new_manager_draw(self):
        b = menus()
        net = Options(2)
        b['boundary'].zero_()
        for key in ('old_manager_logp', 'manager_advantage', 'manager_returns'):
            b[key].zero_()
        loss, stats = objective(net, b)
        self.assertTrue(torch.isfinite(loss))
        self.assertTrue(all(v == 0 for k, v in stats.items() if k.startswith('manager_')))
        loss.backward()
        self.assertTrue(net.action.grad.abs().sum() > 0)
        for grad in (net.preference.grad, net.bias.grad, net.value.grad[-1], net.offset.grad[-1]):
            self.assertTrue(torch.equal(grad, torch.zeros_like(grad)))


if __name__ == '__main__':
    unittest.main()
