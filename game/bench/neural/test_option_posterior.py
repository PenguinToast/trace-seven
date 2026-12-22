"""E1309. Enumerate the hidden manager draws and preserve sampled execution."""
from itertools import product
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import option_posterior as integrated
from option_play import batch
from option_policy import Options, objective as sampled
from test_option_policy import menus
from test_plan_dependence import append, player


class PosteriorTest(unittest.TestCase):
    def test_all_moves_in_one_window_only_and_never_across_games(self):
        actor = player(2, games=3)
        pin = integrated.fingerprint(actor.head)
        # Opening odds 3. Each action 0 multiplies the odds by 4, each 1
        # divides by 4. Later rows would recommend the opposite manager.
        for game, turn, opening, move in ((0, 1, True, 0), (0, 1, False, 1), (0, 2, False, 0),
                                          (0, 5, True, 1), (2, 1, True, 1), (2, 2, False, 1)):
            append(actor, turn, move, [.8, .2], [.2, .8], game=game, opening=opening)
        rows, _ = actor.credited([dict(winner='runner')]*3)
        result = integrated.targets(actor, rows, behavior=pin)
        self.assertEqual(result['windows'], 3)
        b = batch(rows)
        expected = torch.tensor([[r, r, 1., 1.] for r in (12., .75, 3/16)])
        torch.testing.assert_close(b['posterior'][b['boundary']], expected/expected.sum(1, keepdim=True))
        self.assertFalse(b['posterior'][~b['boundary']].count_nonzero())
        self.assertFalse(b['posterior'].requires_grad or b['old_prior'].requires_grad)
        # A shuffled batch strictly inside a plan has no manager update.
        loss, stats = integrated.objective(actor.head, batch([rows[5], rows[1]]))
        loss.backward()
        self.assertTrue(all(v == 0 for k, v in stats.items() if k.startswith('manager_')))
        self.assertFalse(actor.head.preference.grad.count_nonzero())
        self.assertTrue(actor.head.action.grad.count_nonzero())

    def test_conditional_variance_matches_individual_score_gradients(self):
        head = Options(2).double()
        with torch.no_grad():
            head.bias.copy_(torch.tensor([1., -.5, 2., -1.]))
        x = torch.tensor([[1., 2.], [-2., 0.]], dtype=torch.double)
        advantage = torch.tensor([.7, -1.3], dtype=torch.double)
        post = torch.tensor([[.5, .1, .2, .2], [.3, .6, .1, 0.]], dtype=torch.double)
        logp = head.manager(x).log_softmax(1)
        m, v = integrated.moments(x, advantage, logp.detach().exp(), post)
        for j in range(len(x)):
            grads = []
            for code in range(4):
                w, b = torch.autograd.grad(-advantage[j]*logp[j, code], (head.preference, head.bias),
                                           retain_graph=True)
                grads.append(torch.cat((w.flatten(), b)))
            g = torch.stack(grads)
            mean = post[j] @ g
            torch.testing.assert_close(m[j], mean.square().sum())
            torch.testing.assert_close(v[j], post[j] @ (g-mean).square().sum(1))
            torch.testing.assert_close(m[j]+v[j], post[j] @ g.square().sum(1))

    def test_clipped_objective_equals_enumeration_of_both_draws(self):
        b, net = menus(), Options(2)
        # Each window has clipped and unclipped codes. The second
        # advantage has the opposite sign to the first.
        prior = torch.tensor([[.1, .2, .3, .4], [.25]*4, [.3, .2, .4, .1]])
        b['old_prior'] = prior.log().requires_grad_()
        b['posterior'] = torch.tensor([[.4, .25, .15, .2], [0.]*4, [.1, .1, .4, .4]], requires_grad=True)
        with torch.no_grad():
            net.preference[:, 0] = torch.tensor([.25, .21, .25, .29]).log()
            net.preference[:, 1] = torch.tensor([.2, .21, .24, .35]).log()-net.preference[:, 0]
            net.action[:, 0] = torch.tensor([.1, -.5, .3, .2, -.2])
            net.offset.copy_(torch.tensor([.1, .5, -.4, .2, .3, -.2]))

        # Enumerate the manager only. The executor and its critic must
        # always use the actual recorded codes, including at boundaries.
        def recorded(context, moves, logits, base, ignored):
            return net(context, moves, logits, base, b['option'])

        expected = 0.
        metrics = {}
        for i, j in product(range(4), repeat=2):
            weight = float((b['posterior'][0, i]*b['posterior'][2, j]).detach())
            draw = torch.tensor([i, i, j])
            old = torch.tensor([prior[0, i], 1., prior[2, j]]).log()
            score, stats = sampled(recorded, dict(b, option=draw, old_manager_logp=old))
            expected += weight*score
            for k, value in stats.items():
                metrics[k] = metrics.get(k, 0.) + weight*value
        combined, combined_stats = integrated.grouped(net, b)
        torch.testing.assert_close(combined, expected)
        torch.testing.assert_close(combined_stats, metrics)
        combined_grads = torch.autograd.grad(combined, tuple(net.parameters()))
        actual, stats = integrated.objective(net, b)
        torch.testing.assert_close(actual, expected)
        torch.testing.assert_close(stats, metrics)
        self.assertTrue(0 < stats['manager_clip_fraction'] < 1)
        actual.backward()
        self.assertIsNone(b['old_prior'].grad)
        self.assertIsNone(b['posterior'].grad)
        gradients = torch.autograd.grad(expected, tuple(net.parameters()))
        for param, oracle, other in zip(net.parameters(), gradients, combined_grads, strict=True):
            torch.testing.assert_close(other, oracle)
            torch.testing.assert_close(param.grad, oracle)

    def test_grouped_cold_start_never_moves_uniform_manager_under_adam(self):
        net = Options()
        opt = torch.optim.Adam(net.parameters(), lr=.0003)
        with torch.random.fork_rng():
            torch.manual_seed(1311)
            for _ in range(32):
                n = 240
                first = torch.rand(n) < .18
                b = dict(context=torch.randn(n, 192), moves=torch.randn(n, 3, 192),
                         logits=torch.zeros(n, 3), base_value=torch.zeros(n), option=torch.randint(0, 4, (n,)),
                         action=torch.zeros(n, dtype=torch.long), boundary=first, old_logp=torch.tensor(1/3.).log().expand(n),
                         advantage=torch.randn(n), returns=torch.zeros(n), manager_advantage=torch.randn(n),
                         manager_returns=torch.randn(n), posterior=first[:, None]*torch.full((n, 4), .25),
                         old_prior=torch.full((n, 4), .25).log())
                loss, _ = integrated.grouped(net, b)
                opt.zero_grad()
                loss.backward()
                opt.step()
                self.assertFalse(net.preference.count_nonzero() or net.bias.count_nonzero())

    def test_identical_executors_leave_only_manager_entropy(self):
        actor = player(2)
        with torch.no_grad():
            actor.head.action.zero_()
        pin = integrated.fingerprint(actor.head)
        append(actor, 1, 0, [.8, .2], [.2, .8], opening=True)
        append(actor, 2, 1, [.8, .2], [.2, .8])
        rows, _ = actor.credited([dict(winner='runner')])
        result = integrated.targets(actor, rows, behavior=pin)
        self.assertEqual((result['mean2'], result['tv'], result['removed']), (0., 0., 1.))
        b = batch(rows)
        params = actor.head.preference, actor.head.bias
        loss, _ = integrated.objective(actor.head, b)
        logp = actor.head.manager(b['context'][b['boundary']]).log_softmax(1)
        entropy_loss = .003*(logp.exp()*logp).sum(1).mean()
        torch.testing.assert_close(torch.autograd.grad(loss, params), torch.autograd.grad(entropy_loss, params),
                                   atol=1e-7, rtol=1e-6)

    def test_zero_advantage_and_reject_negative_normalized_mass(self):
        actor = player(2)
        pin = integrated.fingerprint(actor.head)
        append(actor, 1, 0, [.8, .2], [.2, .8], opening=True)
        rows, _ = actor.credited([dict(winner='runner')])
        rows[0]['manager_advantage'].zero_()
        result = integrated.targets(actor, rows, behavior=pin)
        self.assertEqual(result['mean2']+result['variance'], 0.)
        self.assertIsNone(result['removed'])
        b = batch(rows)
        b['posterior'][0] = torch.tensor([.5, .5, -.25, .25])
        with self.assertRaisesRegex(ValueError, 'posterior mass'):
            integrated.objective(actor.head, b)

    def test_reject_stale_sample_and_change_to_unplayed_code(self):
        actor = player(2)
        pin = integrated.fingerprint(actor.head)
        append(actor, 1, 0, [.8, .2], [.2, .8], opening=True)
        rows, _ = actor.credited([dict(winner='runner')])
        record = actor.records[0][0]
        old = record['old_logp']
        record['old_logp'] = old+1
        with self.assertRaisesRegex(ValueError, 'Stale'):
            integrated.targets(actor, rows, behavior=pin)
        record['old_logp'] = old
        with torch.no_grad():
            actor.head.action[1+(int(record['option'])+1)%4].zero_()
        with self.assertRaisesRegex(ValueError, 'behavior'):
            integrated.targets(actor, rows, behavior=pin)


if __name__ == '__main__':
    unittest.main()
