"""Tests for server membership and private action history in version two."""
import sys
import unittest
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, batch_rows, schema


class RelationsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(3)
        cls.net = Policy(schema(2), width=32, depth=2)

    def position(self, member, last=1, swapped=False):
        # Two otherwise identical destinations. Only the link supplies
        # information about which of the two contains the known agenda.
        board = np.zeros((4, 32), dtype=np.int16)
        board[:, 1] = [14, 14, 16, 22]
        board[2, 0] = self.net.spec['cardIds'].index('offworld_office') + 1
        board[2, 21] = member
        board[3, 3] = last
        actions = np.zeros((2, 36), dtype=np.int16)
        actions[:, 1] = 3
        actions[:, 3] = [1, 2]
        if swapped:
            board = board[[2, 3, 0, 1]]
            board[0, 21] += 2
            actions[:, 3] += 2
        return np.concatenate([np.array([4, 2, 0, 0], dtype=np.int16), np.zeros(48, dtype=np.int16),
                               board.ravel(), actions.ravel(), np.full(4, -1, dtype=np.int16)])

    def test_enable_routes_preserves_optimizer_state_and_survives_checkpoint_reload(self):
        import tempfile
        from types import SimpleNamespace
        from model import save, load
        from train import make_optimizer

        for split in (None, 'shared'):
            args = SimpleNamespace(lr=.001, reset_optimizer=False, route_features=False, belief_mode=split)
            net = Policy(self.net.spec, width=16, depth=1)
            start = make_optimizer(net, None, args)
            # Include parameters before, within and after the isolated belief group.
            sum(p.sum() * (i + 1) for i, p in enumerate(net.parameters())).backward()
            start.step()
            moments = {p: start.state[p]['exp_avg'].clone() for p in net.parameters()}
            x = batch_rows([self.position(1)], 'cpu', net.spec)
            hidden = torch.zeros(1, net.width)
            base = net(*x, hidden=hidden)
            before = torch.get_rng_state()
            args.route_features = True
            opt = make_optimizer(net, dict(optimizer=start.state_dict()), args)
            torch.testing.assert_close(torch.get_rng_state(), before)
            for a, b in zip(base, net(*x, hidden=hidden)):
                torch.testing.assert_close(a, b, atol=0, rtol=0)
            for p, moment in moments.items():
                torch.testing.assert_close(opt.state[p]['exp_avg'], moment)
            opt.zero_grad()
            net.routes.weight.sum().backward()
            opt.step()
            self.assertTrue(net.routes.weight.ne(0.).all())
            with tempfile.TemporaryDirectory() as d:
                path = Path(d) / 'resumed.pt'
                save(path, net, opt, 1)
                other, checkpoint = load(path, net.spec, 'cpu')
                resumed = make_optimizer(other, checkpoint, args)
                for p, q in zip(net.parameters(), other.parameters(), strict=True):
                    torch.testing.assert_close(p, q)
                    torch.testing.assert_close(opt.state[p], resumed.state[q])

    def test_seat_projection_forks_without_changing_logits_and_routes_each_move(self):
        from io import BytesIO
        from model import load
        net = Policy(self.net.spec, width=16, depth=1, mechanics=True)
        x = batch_rows([self.position(i) for i in (1, 2, 1, 2)], 'cpu', net.spec)
        state, _, actions = x
        state[:, 0] = torch.tensor([1, 0, 1, 0])
        actions[1, 1] = 0
        hidden = torch.zeros(4, net.width)
        base = net(*x, hidden=hidden)
        keys = list(net.state_dict())
        rng = torch.get_rng_state()
        net.enable_seat_projection()
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        self.assertEqual(list(net.state_dict()), keys + ['runner_projection.weight', 'runner_projection.bias'])
        for a, b in zip(base, net(*x, hidden=hidden), strict=True):
            torch.testing.assert_close(a, b, atol=0, rtol=0)
        # Include a singleton between two full Runner menus so the packed
        # positions cannot be mapped back to a seat by packed offset alone.
        index = (actions[:, :, 1] != 0).flatten().nonzero().flatten()
        layout = (index, torch.tensor([0, 2, 3, 5]))
        with torch.no_grad():
            net.runner_projection.weight.neg_()
        net.enable_seat_projection()
        dense = net(*x, hidden=hidden)[0]
        torch.testing.assert_close(dense[1::2], base[0][1::2], atol=0, rtol=0)
        self.assertFalse(torch.equal(dense[::2], base[0][::2]))
        for option in (None, layout):
            logits = net(*x, hidden=hidden, readout_layout=option)[0]
            torch.testing.assert_close(logits, dense)
            for row in (0, 1):
                net.zero_grad()
                logits[row, 0].backward(retain_graph=True)
                for seat, layer in enumerate((net.runner_projection, net.policy[1])):
                    self.assertEqual(bool(layer.weight.grad.count_nonzero()), row == seat)
        buf = BytesIO()
        torch.save(dict(schema=net.spec, config=net.config, model=net.state_dict(),
                        catalog_hash=net.catalog_hash), buf)
        buf.seek(0)
        restored, _ = load(buf, net.spec, 'cpu')
        torch.testing.assert_close(restored(*x, hidden=hidden)[0], dense, atol=0, rtol=0)

    def test_destination_follows_members_after_renumbering(self):
        positions = [self.position(1), self.position(2), self.position(1, swapped=True)]
        x = batch_rows(positions, 'cpu', self.net.spec)
        logits, value, _, memory = self.net(*x, hidden=torch.zeros(3, self.net.width))
        self.assertFalse(torch.isclose(*logits[0].unbind()))
        torch.testing.assert_close(logits[0], logits[1].flip(0))
        torch.testing.assert_close(logits[0], logits[2])
        torch.testing.assert_close(value[0], value[2])
        torch.testing.assert_close(memory[0], memory[2])
        logits[0, 0].backward()
        self.assertGreater(self.net.send[0].weight.grad.abs().sum().item(), 0)

    def test_memory_observes_last_choice_but_never_current_answer_or_labels(self):
        first = self.position(1, last=2)
        changed = first.copy()
        changed[2:4], changed[-4:] = [1, -1], 1
        positions = [first, changed, self.position(1, last=3)]
        x = batch_rows(positions, 'cpu', self.net.spec)
        logits, value, belief, memory = self.net(*x, hidden=torch.zeros(3, self.net.width))
        for array in (logits, value, belief, memory):
            torch.testing.assert_close(array[0], array[1])
        self.assertFalse(torch.allclose(memory[0], memory[2]))

    def test_effect_prediction_cannot_feed_back_the_demonstrated_action(self):
        net = Policy(self.net.spec, width=32, depth=2, mechanics=True)
        x = batch_rows([self.position(1), self.position(1)], 'cpu', net.spec)
        outputs = net(*x, hidden=torch.zeros(2, 32), selected=torch.tensor([0, 1]))
        for array in outputs[:4]:
            torch.testing.assert_close(array[0], array[1])
        self.assertFalse(torch.allclose(outputs[4][0], outputs[4][1]))

    def test_server_for_installed_source_only_when_destination_missing(self):
        net = Policy(self.net.spec, width=32, depth=2, server_context=True)
        state, board, _ = batch_rows([self.position(1), self.position(2)], 'cpu', net.spec)
        actions = torch.zeros(2, 6, 36, dtype=torch.int)
        actions[:, :, 1] = torch.tensor([5, 6, 7, 4, 7, 5])
        actions[:, :, 2] = torch.tensor([3, 3, 3, 3, 0, 3])
        actions[:, -1, 3] = 2
        self.assertEqual(net.destinations(board, actions).tolist(), [[1, 1, 1, 0, 0, 2], [2, 2, 2, 0, 0, 2]])
        logits = net(state, board, actions, hidden=torch.zeros(2, 32))[0]
        torch.testing.assert_close(logits[1, 0], logits[1, -1])
        self.assertFalse(torch.isclose(logits[0, 0], logits[0, -1]))

    def test_equal_kind_mass_for_neutral_logits_with_padding(self):
        net = Policy(self.net.spec, width=32, depth=2, kind_balance=1.)
        state, board, _ = batch_rows([self.position(1)], 'cpu', net.spec)
        actions = torch.zeros(1, 5, 36, dtype=torch.int)
        actions[0, :, 1] = torch.tensor([4, 4, 5, 4, 0])
        torch.nn.init.zeros_(net.policy[-1].weight)
        def probabilities():
            return net(state, board, actions, hidden=torch.zeros(1, 32))[0].softmax(1)[0]
        torch.testing.assert_close(probabilities(), torch.tensor([1/6, 1/6, .5, 1/6, 0.]))
        net.configure_actions(kind_balance=0.)
        torch.testing.assert_close(probabilities(), torch.tensor([.25, .25, .25, .25, 0.]))


if __name__ == '__main__':
    unittest.main()
