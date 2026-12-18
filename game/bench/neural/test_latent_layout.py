"""CPU checks for the latent bank, attention sources and checkpoint compatibility."""
from contextlib import ExitStack
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, layout_options, load, save


SPEC = dict(version=2, cardIds=['hedge_fund', 'sure_gamble'],
            dimensions=dict(state=48, board=32, actions=36))


class LatentLayout(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(27)
        # Two consecutive decisions per seat with two registrations, a linked
        # live card and menus with different amounts of padding.
        state = torch.zeros(4, 48, dtype=torch.int)
        state[:, 0] = torch.tensor([0, 0, 1, 1])
        board = torch.zeros(4, 4, 32, dtype=torch.int)
        board[:, :, :2] = torch.tensor([[1, 1], [2, 2], [0, 14], [0, 16]])
        board[:, 3, 21] = 3
        actions = torch.zeros(4, 3, 36, dtype=torch.int)
        actions[:, :, 1] = torch.tensor([1, 2, 3])
        actions[:, 2, 3] = 3
        actions[::2, 2] = 0
        self.inputs = (state, board, actions, torch.zeros(2, 16))

    def test_board_reads_use_the_selected_layers_and_moves_see_every_latent(self):
        for layout, tokens, reads in [('alternating', 8, [7, 8, 7, 8, 7, 8]),
                                      ('two-read', 16, [7, 16, 7, 16, 16, 16]),
                                      ('two-read', 32, [7, 32, 7, 32, 32, 32])]:
            with self.subTest(layout=layout, tokens=tokens), ExitStack() as hooks:
                net = Policy(SPEC, width=16, depth=6, latent_tokens=tokens, depth_layout=layout)
                lengths = []
                for layer in [*net.blocks, net.readout]:
                    hooks.enter_context(layer.kv.register_forward_pre_hook(
                        lambda _, args: lengths.append(args[0].size(1))))
                net(*self.inputs)
                self.assertEqual(lengths, [*reads, tokens])

    def test_defaults_keep_legacy_config_and_initialization(self):
        net = Policy(SPEC, width=16)
        self.assertEqual(net.config, dict(width=16, depth=4, mechanics=False))
        self.assertEqual(net.queries.shape, (8, 16))
        torch.manual_seed(27)
        explicit = Policy(SPEC, width=16, latent_tokens=8, depth_layout='alternating')
        self.assertEqual(net.config, explicit.config)
        torch.testing.assert_close(net.state_dict(), explicit.state_dict(), rtol=0, atol=0)

    def test_training_flags_cannot_reinterpret_checkpoint_with_same_weight_shapes(self):
        import native
        import train
        for parse, base in ((native.arguments, ['games.json', 'result']),
                            (train.arguments, ['ppo', '--output', 'result.pt'])):
            self.assertEqual(layout_options(parse(base)), {})
            settings = parse(base + ['--latent-tokens', '16', '--depth', '5', '--depth-layout', 'two-read'])
            expected = dict(latent_tokens=16, depth_layout='two-read')
            self.assertEqual(layout_options(settings, expected), expected)
            with self.assertRaisesRegex(ValueError, 'depth_layout'):
                layout_options(settings, dict(latent_tokens=16))
            with self.assertRaisesRegex(ValueError, 'latent_tokens'):
                layout_options(settings, dict(depth_layout='two-read'))

    def test_checkpoint_keeps_exact_policy_and_next_update(self):
        def update(net, optimizer):
            optimizer.zero_grad(set_to_none=True)
            logits, value, belief, hidden = net(*self.inputs, registered=2)
            self.assertTrue(torch.equal(logits.isneginf(), self.inputs[2][:, :, 1] == 0))
            self.assertEqual(hidden.shape, (2, 16))
            loss = -logits.log_softmax(1)[:, 0].mean() + value.square().mean() + belief.square().mean()
            loss.backward()
            self.assertTrue(torch.isfinite(net.queries.grad).all())
            self.assertTrue(net.queries.grad.abs().sum(1).gt(0).all())
            optimizer.step()

        for settings in ({}, dict(latent_tokens=16), dict(depth_layout='two-read'),
                         dict(latent_tokens=32, depth_layout='two-read')):
            with self.subTest(**settings), TemporaryDirectory() as d:
                net = Policy(SPEC, width=16, depth=6, **settings)
                opt = torch.optim.AdamW(net.parameters())
                update(net, opt)
                path = Path(d) / 'policy.pt'
                save(path, net, opt, 1)
                other, checkpoint = load(path, SPEC, 'cpu')
                self.assertEqual(checkpoint['config'], dict(width=16, depth=6, mechanics=False, **settings))
                resumed = torch.optim.AdamW(other.parameters())
                resumed.load_state_dict(checkpoint['optimizer'])
                with torch.inference_mode():
                    torch.testing.assert_close(net.eval()(*self.inputs), other.eval()(*self.inputs), rtol=0, atol=0)
                update(net.train(), opt)
                update(other.train(), resumed)
                torch.testing.assert_close(net.state_dict(), other.state_dict(), rtol=0, atol=0)
                torch.testing.assert_close(opt.state_dict(), resumed.state_dict(), rtol=0, atol=0)

    def test_rejects_invalid_banks_or_layouts(self):
        for value in (0, -1, 8., True, None):
            with self.subTest(tokens=value), self.assertRaisesRegex(ValueError, 'latent tokens'):
                Policy(SPEC, latent_tokens=value)
        for settings in (dict(depth_layout='unknown'), dict(depth_layout='two-read', depth=2),
                         dict(depth=4.5), dict(depth=True)):
            with self.subTest(**settings), self.assertRaisesRegex(ValueError, 'depth'):
                Policy(SPEC, **settings)


if __name__ == '__main__':
    unittest.main()
