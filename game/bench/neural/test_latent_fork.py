"""CPU coverage for exact replica weights, shifted optimizer IDs and post-update splitting."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from latent_fork import drift, fork, split_after_step
from model import Policy


SPEC = dict(version=2, cardIds=['hedge_fund', 'sure_gamble'],
            dimensions=dict(state=48, board=32, actions=36))


def restore(net, state):
    opt = torch.optim.AdamW(net.parameters())
    opt.load_state_dict(state['optimizer'])
    return opt


class LatentForkTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(31)
        self.net = Policy(SPEC, width=16, depth=3, mechanics=True)
        state = torch.zeros(6, 48, dtype=torch.int)
        state[:, 0] = torch.tensor([0, 0, 0, 1, 1, 1])
        state[:, 5] = torch.tensor([6, 4, 2, 2, 3, 7])
        board = torch.zeros(6, 5, 32, dtype=torch.int)
        board[:, :, :2] = torch.tensor([[1, 1], [2, 2], [0, 14], [0, 16], [0, 22]])
        board[:, 3, 21] = 3
        board[:, 4, 3] = torch.arange(1, 7)
        actions = torch.zeros(6, 3, 36, dtype=torch.int)
        actions[:, :, 1] = torch.tensor([1, 2, 3])
        actions[:, 2, 3] = 3
        actions[::2, 2] = 0
        self.inputs = state, board, actions, torch.randn(2, 16) * .1
        opt = torch.optim.AdamW(self.net.parameters(), lr=.001, amsgrad=True)
        self.backward(self.net)
        opt.step()
        self.parent = dict(schema=SPEC, config=self.net.config, catalog_hash=self.net.catalog_hash,
                           model=self.net.state_dict(), optimizer=opt.state_dict(), step=1067,
                           metadata=dict(teacher_free=True, games=48, progress_schedule=dict(start=0)))

    def backward(self, net):
        net.zero_grad(set_to_none=True)
        logits, value, belief, hidden, effects = net(*self.inputs, selected=torch.zeros(6, dtype=torch.long))
        (-logits.log_softmax(1)[:, 0].mean() + value.square().mean()
         + belief.square().mean() + hidden.square().mean() + effects.square().mean()).backward()

    def check_parent(self, state):
        self.assertEqual(state.keys(), self.parent.keys())
        for key, value in state.items():
            if key in ('model', 'optimizer'):
                torch.testing.assert_close(value, self.parent[key], rtol=0, atol=0)
            else:
                self.assertEqual(value, self.parent[key])

    def test_equal_copies_preserve_both_seats_memory_predictions_and_gradient_sums(self):
        self.backward(self.net)
        for n in (8, 16, 32):
            with self.subTest(tokens=n):
                rng = torch.get_rng_state()
                net, state = fork(self.parent, latent_tokens=n)
                self.assertTrue(torch.equal(rng, torch.get_rng_state()))
                self.assertEqual(state['metadata'], self.parent['metadata'])
                self.assertEqual(state['step'], 1067)
                self.assertTrue(torch.equal(net.queries, self.net.queries.repeat_interleave(n // 8, dim=0)))
                if n == 8:
                    self.check_parent(state)
                report = drift(self.net, net, *self.inputs)
                self.assertEqual(report['changed_top'], 0)
                self.assertLess(max(report.values()), 4e-6)
                self.backward(net)
                grads = net.queries.grad.reshape(8, n // 8, -1)
                torch.testing.assert_close(grads.sum(1), self.net.queries.grad, rtol=1e-4, atol=2e-6)
                torch.testing.assert_close(grads, grads[:, :1].expand_as(grads), rtol=1e-4, atol=2e-6)
                torch.testing.assert_close(net.history.weight_ih_l0.grad, self.net.history.weight_ih_l0.grad,
                                           rtol=1e-4, atol=2e-6)

    def test_depth_migration_preserves_moments_by_name_and_new_layers_learn(self):
        original = deepcopy(self.parent)
        control, _ = fork(self.parent, depth=6)
        self.assertEqual(max(drift(self.net, control, *self.inputs).values()), 0)
        net, state = fork(self.parent, latent_tokens=32, depth=6)
        self.assertEqual(tuple(net._board_reads), (0, 2))
        self.assertEqual(tuple(fork(self.parent, depth=6, depth_layout='alternating')[0]._board_reads), (0, 2, 4))
        self.assertLess(max(drift(self.net, net, *self.inputs).values()), 4e-6)
        torch.testing.assert_close(control.blocks[3:].state_dict(), net.blocks[3:].state_dict(), rtol=0, atol=0)
        opt = restore(net, state)
        params = dict(net.named_parameters())
        for i, (name, p) in enumerate(self.net.named_parameters()):
            before, after = self.parent['optimizer']['state'][i], opt.state[params[name]]
            for key, value in before.items():
                if name == 'queries' and key != 'step':
                    value = value.repeat_interleave(4, dim=0) / (4 if key == 'exp_avg' else 16)
                self.assertTrue(torch.equal(value, after[key]), (name, key))
            self.assertNotEqual(p.data_ptr(), params[name].data_ptr())
        self.assertNotIn(net.blocks[3].out.weight, opt.state)
        self.backward(net)
        opt.step()
        self.assertGreater(net.blocks[3].out.weight.norm(), 0)
        self.assertGreater(net.blocks[5].ff[-1].weight.norm(), 0)
        self.assertEqual(opt.state[net.blocks[3].out.weight]['step'], 1)
        self.assertEqual(opt.state[net.history.weight_ih_l0]['step'], 2)
        self.check_parent(original)

    def test_centered_split_only_after_first_update_and_reload_matches_next_update(self):
        pairs = [fork(self.parent, latent_tokens=32) for _ in range(3)]
        optimizers = [restore(*pair) for pair in pairs]
        rng = torch.get_rng_state()
        for (net, _), opt, fraction in zip(pairs, optimizers, [0., .01, .01], strict=True):
            split_after_step(net, opt, fraction=fraction, seed=221)
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        control, split, duplicate = [net for net, _ in pairs]
        self.assertEqual(max(drift(control, split, *self.inputs).values()), 0.)
        for (net, _), opt in zip(pairs, optimizers, strict=True):
            self.backward(net)
            opt.step()
        torch.testing.assert_close(split.state_dict(), duplicate.state_dict(), rtol=0, atol=0)
        torch.testing.assert_close(optimizers[0].state_dict(), optimizers[1].state_dict(), rtol=0, atol=0)
        changes = (split.queries - control.queries).view(8, 4, -1)
        self.assertLess(changes.mean(1).abs().max(), 1e-7)
        expected = self.net.queries.norm(dim=1)[:, None].expand(8, 4) * .01
        torch.testing.assert_close(changes.norm(dim=2), expected, rtol=1e-4, atol=1e-7)
        with self.assertRaisesRegex(ValueError, 'duplicated'):
            split_after_step(split, optimizers[1], fraction=.01, seed=221)
        resumed = Policy(SPEC, **split.config)
        resumed.load_state_dict(split.state_dict())
        opt = torch.optim.AdamW(resumed.parameters())
        opt.load_state_dict(deepcopy(optimizers[1].state_dict()))
        for net, optimizer in [(resumed, opt), (split, optimizers[1])]:
            self.backward(net)
            optimizer.step()
        torch.testing.assert_close(split.state_dict(), resumed.state_dict(), rtol=0, atol=0)

    def test_invalid_provenance_and_incompatible_optimizer_or_layout_rejected(self):
        for settings in [dict(latent_tokens=12), dict(depth=2), dict(seed=True)]:
            with self.assertRaises(ValueError):
                fork(self.parent, **settings)
        for change in [dict(metadata=dict(teacher_free=False, games=48)), dict(schema=dict(SPEC, profile='compact')),
                       dict(catalog_hash='wrong'), dict(optimizer={}), dict(step=0)]:
            with self.assertRaises(ValueError):
                fork(dict(self.parent, **change))
        for fraction in [float('nan'), -1., 1.1, True]:
            with self.assertRaises(ValueError):
                split_after_step(self.net, None, fraction=fraction, seed=0)
        state = deepcopy(self.parent)
        state['optimizer']['state'][0]['exp_avg_sq'][0, 0] = -1.
        with self.assertRaisesRegex(ValueError, 'second moment'):
            fork(state, latent_tokens=16)
        state = deepcopy(self.parent)
        state['optimizer']['param_groups'][0]['params'].reverse()
        with self.assertRaisesRegex(ValueError, 'ordered AdamW'):
            fork(state)
        # An existing five-block alternating parent already reads block 5.
        _, deeper = fork(self.parent, depth=5, depth_layout='alternating')
        with self.assertRaisesRegex(ValueError, 'Cannot change'):
            fork(deeper, depth=6)


if __name__ == '__main__':
    unittest.main()
