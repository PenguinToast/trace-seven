"""CPU checks of the two board attention alternatives and checkpoint boundaries."""
from pathlib import Path
import sys
import tempfile
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import HISTORY_PROFILE, Policy, load, save


SPEC = dict(version=2, cardIds=['palisade', 'unity', 'botulus', 'cleaver', 'muse', 'azef_protocol'],
            dimensions=dict(state=48, board=32, actions=36))
MODES = ('server', 'breaker')


def sample():
    # Two seats, three observations each. Groups identify one-based summary
    # slots, independent of the site's visible position in the server list.
    state = torch.zeros(6, 48, dtype=torch.int32)
    state[3:, 0] = 1
    board = torch.zeros(6, 19, 32, dtype=torch.int32)
    board[:, :, :2] = torch.tensor([
        [1, 1], [2, 2], [2, 13], [5, 13], [4, 17], [2, 17], [2, 17], [4, 6],
        [0, 14], [1, 15], [0, 15], [3, 17], [0, 16], [0, 14], [0, 15], [6, 16],
        [1, 24], [2, 22], [0, 0]])
    board[:, 4:7, 20] = 4
    board[:, 4:7, 26] = torch.tensor([1, -1, 0])  # installed, held, unspecified
    board[:, 8:13, 2] = 1
    board[:, 9:13, 3] = torch.tensor([1, 2, 2, 1])
    board[:, 9:13, 21] = 9
    board[:, 11, 20] = 11
    board[:, 13:16, 2] = 2
    board[:, 14:16, 3] = 1
    board[:, 14:16, 21] = 14
    board[:, 15, 7] = torch.arange(6)
    board[:, 16, 20:22] = torch.tensor([10, 9])
    board[:, 17, 3] = 4
    actions = torch.zeros(6, 4, 36, dtype=torch.int32)
    actions[:, :3, 1:4] = torch.tensor([[3, 0, 9], [3, 0, 14], [8, 3, 10]])
    return state, board, actions, torch.randn(2, 16)


class RelationTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(76)

    def test_neutral_append_preserves_rng_history_and_every_existing_parameter(self):
        inputs = sample()
        rng = torch.get_rng_state()
        parent = Policy(SPEC, width=16, depth=2).eval()
        after = torch.get_rng_state()
        self.assertIsNone(parent.relation)
        self.assertNotIn('relation_attention', parent.config)
        expected = parent(*inputs)
        for mode in MODES:
            torch.set_rng_state(rng)
            net = Policy(SPEC, width=16, depth=2, relation_attention=mode).eval()
            self.assertTrue(torch.equal(after, torch.get_rng_state()))
            old = [(k, p) for k, p in net.named_parameters() if not k.startswith('relation.')]
            self.assertEqual(list(dict(old)), list(dict(parent.named_parameters())))
            torch.testing.assert_close(dict(old), dict(parent.named_parameters()), rtol=0, atol=0)
            torch.testing.assert_close(net(*inputs), expected, rtol=0, atol=0)
            net.enable_relation_attention(mode)
            self.assertFalse(net.relation.training)
            with self.assertRaises(ValueError):
                net.enable_relation_attention(MODES[1 - MODES.index(mode)])
        with self.assertRaises(ValueError):
            Policy(SPEC, width=16, relation_attention='other')
        with self.assertRaisesRegex(ValueError, 'version two'):
            Policy(dict(SPEC, version=1), width=16, relation_attention='breaker')

    def test_gradients_identify_exact_neighbours_including_hidden_ice(self):
        _, board, *_ = sample()
        board[1].zero_()  # empty graph lane
        board[2, [2, 4], 0] = 0  # visible ice but no known installed breaker
        pieces = torch.randn(6, 19, 16, requires_grad=True)
        for mode in MODES:
            head = Policy(SPEC, width=16, relation_attention=mode).relation
            torch.nn.init.normal_(head.out.weight)
            delta = head(pieces, board)
            self.assertTrue(torch.isfinite(delta).all())
            self.assertFalse(delta[1].any())
            if mode == 'server':
                expected = {i: list(range(8, 13)) for i in range(8, 13)}
                expected.update({i: list(range(13, 16)) for i in range(13, 16)})
            else:
                self.assertFalse(delta[2].any())
                # The query itself also gets gradient via the null key.
                expected = {i: [i, 9, 10, 14] for i in (2, 4)}
                expected.update({i: [2, 4, i] for i in (9, 10, 14)})
            self.assertEqual(delta[0].any(-1).nonzero().flatten().tolist(), list(expected))
            for dest, rows in expected.items():
                grad, = torch.autograd.grad(delta[0, dest].sum(), pieces, retain_graph=True)
                self.assertTrue(torch.isfinite(grad).all())
                self.assertEqual(grad[0].any(-1).nonzero().flatten().tolist(), rows)
                self.assertFalse(grad[1:].any())

    def test_receiving_rows_reach_action_lookups_and_preserve_order_and_destination(self):
        state, board, moves, hidden = sample()
        # Change an unknown ice position on only the first server.
        board[1, 9:11, 3] = torch.tensor([2, 1])
        net = Policy(SPEC, width=16, relation_attention='server')
        torch.nn.init.normal_(net.relation.out.weight)
        read = []
        with net.target.register_forward_pre_hook(lambda _, xs: read.append(xs[0])):
            net(state, board, moves, hidden)
        targets, = read
        self.assertFalse(torch.equal(targets[0, 0], targets[1, 0]))
        self.assertFalse(torch.equal(targets[0, 0], targets[0, 1]))
        # The first server is independent of the other root's advancement.
        torch.testing.assert_close(targets[0, 0], targets[2, 0], rtol=0, atol=0)
        self.assertFalse(torch.equal(targets[0, 1], targets[2, 1]))
        self.assertFalse(targets[:, 3].any())

    def test_recurrent_prefix_and_packed_board_restore_links_before_mixing(self):
        inputs = sample()
        board = inputs[1]
        n, width, _ = board.shape
        packed = board.clone()
        links = packed[:, :, 20:22]
        links += (links > 0) * (1 + torch.arange(n, dtype=board.dtype)[:, None, None] * width)
        packed = torch.cat((board.new_zeros(1, 1, 32), packed.reshape(1, -1, 32)), 1)
        inverse = torch.arange(1, n * width + 1).view(n, -1)
        inverse[:, 2] = 3  # same installed breaker, different neighbours
        inverse[:, -1] = 0
        layout = packed, inverse.flatten()
        board[1, 9, 12] = packed[0, 1 + width + 9, 12] = 8
        for mode in MODES:
            net = Policy(SPEC, width=16, depth=2, relation_attention=mode)
            torch.nn.init.normal_(net.relation.out.weight, std=.1)

            def derivatives(**kwargs):
                logits, value, _, history = net(*inputs, compute_belief=False, **kwargs)
                loss = logits[:, 0].sum() + value.sum() + history.sum()
                return logits, value, history, torch.autograd.grad(loss, net.relation.parameters())

            expected = derivatives()
            for opts in (dict(registered=2), dict(board_layout=layout)):
                torch.testing.assert_close(derivatives(**opts), expected, rtol=1e-5, atol=2e-6)

    def test_policy_gradients_open_both_paths_and_checkpoint_requires_matching_plan(self):
        inputs = sample()
        for mode in MODES:
            net = Policy(SPEC, width=16, depth=2)
            net.enable_relation_attention(mode)
            opt = torch.optim.AdamW(net.parameters(), lr=.01)
            for step in range(2):
                opt.zero_grad(set_to_none=True)
                logits = net(*inputs)[0]
                self.assertTrue(logits[:, -1].isneginf().all())
                (-logits.log_softmax(1)[:, 0].mean()).backward()
                self.assertTrue(net.relation.out.weight.grad.any())
                for grad in net.relation.qkv.weight.grad.chunk(3):
                    self.assertTrue(torch.isfinite(grad).all())
                    self.assertEqual(bool(grad.any()), step > 0)
                opt.step()
            plan = dict(mode=mode, at=245760, parent='8a'*32, seed=103)
            with tempfile.TemporaryDirectory() as folder:
                path = Path(folder) / 'checkpoint.pt'
                with self.assertRaises(ValueError):
                    save(path, net, opt, 2)
                with self.assertRaises(ValueError):
                    save(path, Policy(dict(SPEC, profile=HISTORY_PROFILE), width=16, relation_attention=mode),
                         opt, 2, relation_fork=plan)
                self.assertFalse(path.exists())
                save(path, net, opt, 2, relation_fork=plan)
                restored, checkpoint = load(path, SPEC, 'cpu')
                self.assertEqual(checkpoint['config']['relation_attention'], mode)
                torch.testing.assert_close(restored(*inputs), net(*inputs), atol=0, rtol=0)
                checkpoint['metadata']['relation_fork']['mode'] = MODES[1 - MODES.index(mode)]
                torch.save(checkpoint, path)
                with self.assertRaisesRegex(ValueError, 'matching'):
                    load(path, SPEC, 'cpu')


if __name__ == '__main__':
    unittest.main()
