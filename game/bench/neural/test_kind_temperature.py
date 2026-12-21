"""CPU invariants for E1052's sampling experiment and registration split."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kind_calibration import Menus, summarize
from kind_capture import capture
from kind_temperature import adjust


def tiny():
    # The first two targets share a kind and a printed design.
    return dict(deal=np.array([0, 0, 1]), width=np.array([3, 2, 2]),
                card=np.array([3, 3, 0, 3, 0, 0, 2]), kind=np.array([4, 4, 2, 4, 2, 2, 4]),
                logits=np.log([.01, .09, .9, .2, .8, .4, .6]), counts=np.array([5, 2]))


class KindTest(unittest.TestCase):
    def test_temperature_preserves_within_kind_odds_and_differentiates_mass(self):
        state = torch.zeros(2, 48, dtype=torch.int32)
        state[:, :2], state[:, 3] = 1, 2
        actions = torch.zeros(2, 5, 36, dtype=torch.int32)
        actions[:, :, 1] = torch.tensor([3, 1, 3, 8, 0])
        logits = torch.tensor([[.1, -.2, .4, .8, -torch.inf],
                               [-132., 3., -133., -170., -torch.inf]], requires_grad=True)
        adjusted = adjust(state, actions, logits, 1.7)
        x = logits[:, :4].double()
        mass = torch.stack([torch.logsumexp(x[:, [0, 2]], dim=1), x[:, 1], x[:, 3]], dim=1)
        expected = x-mass[:, [0, 1, 0, 2]]+(mass/1.7).log_softmax(1)[:, [0, 1, 0, 2]]
        actual = adjusted.log_softmax(1)[:, :4]
        torch.testing.assert_close(actual.double(), expected, atol=2e-5, rtol=2e-6)
        torch.testing.assert_close(adjusted[:, 0]-adjusted[:, 2], logits[:, 0]-logits[:, 2])
        weight = torch.arange(8).reshape(2, 4)
        grad, = torch.autograd.grad((actual*weight).sum(), logits)
        ref, = torch.autograd.grad((expected*weight).sum(), logits)
        torch.testing.assert_close(grad, ref, atol=2e-6, rtol=1e-5)
        self.assertTrue(adjusted[:, -1].isneginf().all())

    def test_no_change_outside_runner_main_or_for_dead_rows(self):
        state = torch.zeros(7, 48, dtype=torch.int32)
        state[:, :2], state[:, 3] = 1, 2
        state[0, 0], state[1, 1], state[2, 3], state[3, 24] = 0, 0, 3, 1
        actions = torch.zeros(7, 2, 36, dtype=torch.int32)
        actions[:, :, 1] = torch.tensor([4, 2])
        actions[4, 1, 1] = 4
        actions[5, 1, 1] = 0
        actions[6, :, 1] = 0
        logits = torch.tensor([[2., -2.]]*5+[[0., -torch.inf], [-torch.inf, -torch.inf]], requires_grad=True)
        actual = adjust(state, actions, logits, 2.)
        self.assertTrue(torch.equal(actual, logits))
        actual[actual.isfinite()].sum().backward()
        torch.testing.assert_close(logits.grad, logits.isfinite().float())

    def test_repeated_title_targets_and_off_phase_denominator(self):
        menus = Menus.from_tables([tiny()], [0])
        ordinary, _ = menus.score('ordinary', 0.)
        # Play probability .10 on one menu, .20 on the next.
        # Expected Play count .28, Draw count .98.
        np.testing.assert_allclose(ordinary[0, :2], [1.26, .28])
        np.testing.assert_array_equal(ordinary[1], 0)
        scales, target = menus.fit()
        for arm in ('common', 'flat', 'kind'):
            scored, _ = menus.score(arm, scales[arm])
            self.assertAlmostEqual(scored[0, 4]/5, target)
        changed = tiny()
        changed['logits'][-2:] += [-4., 8.]
        self.assertEqual((scales, target), Menus.from_tables([changed], [0]).fit())
        self.assertEqual(Menus.from_tables([tiny()], [1]).owner.tolist(), [1])

    def test_joint_resampling_counts_each_registration_and_all_streams(self):
        pairs = [[dict(side=side, identity='id', cards={str(i): 1}) for side in ('corp', 'runner')]
                 for i in range(6)]
        pairs[0][0], pairs[2][1] = pairs[1][0], pairs[1][1]
        data = np.zeros((24, 4, 6))
        data[:, -1, :4] = 1.
        data[:, -1, 4:] = 2.
        result = summarize(pairs, list(range(6)), data, np.full(24, 8), draws=50)
        self.assertEqual((result['games'], result['groups']), (24, 4))
        for row in result['estimates']['ordinary']['paired95']:
            np.testing.assert_array_equal(row, [1., 1., 1., 1., .25, .25])
        with self.assertRaisesRegex(ValueError, 'crossed'):
            summarize(pairs, [0, 2], data, np.full(24, 8))

    def test_block_capture_matches_stepwise_history_and_ignores_future_answers(self):
        import model
        from test_relations import SPEC, sample
        torch.manual_seed(1052)
        net = model.Policy(SPEC, width=16, depth=2).eval()
        state, board, actions, _ = sample()
        state[:, 1], state[:, 3] = 1, 2
        hist = []
        for i in range(34):
            j = 3+i % 3
            width = 1 if i % 5 == 0 else 3
            row = np.concatenate(([19, width, 0, 0], state[j].numpy(), board[j].flatten().numpy(),
                                  actions[j, :width].flatten().numpy(), [-1]*19)).astype(np.int16)
            row[4+24] = int(i % 7 == 0)
            hist.append(row)
        data = capture(model, net, [hist, hist[:6]])
        expected = []
        with torch.inference_mode():
            h = torch.zeros(1, 16)
            for row in hist:
                y, _, _, h = net(*model.batch_rows([row], net.device, net.spec), h, compute_belief=False)
                if row[1] > 1 and not row[28]:
                    expected.extend(y[0].tolist())
        full = np.repeat(data['deal'] == 0, data['width'])
        np.testing.assert_allclose(data['logits'][full], expected, atol=2e-6)
        for row in hist:
            row[2:4], row[-19:] = [row[1]-1, 1], 42
        altered = capture(model, net, [hist, hist[:6]])
        for key in data:
            np.testing.assert_array_equal(data[key], altered[key])


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
