"""E734. Compact-9 Runner-only offsets, padding, legal gates and PPO derivatives."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_prior as prior
from play_prior import np, torch


class PlayPriorTest(unittest.TestCase):
    def setUp(self):
        self.spec = dict(version=2, dimensions=dict(state=48, board=32, actions=36),
                         profile='manual-compact-9-pass', cardIds=['a', 'b', 'c', 'd'])
        # Runner designs 1 and 2 have opposite usage, 3 is ineligible and
        # design 4 has never been offered. Anonymous print zero is neutral.
        counts = (tuple(self.spec['cardIds']), np.array([False, True, True, False, True]),
                  np.array([0., 1000., 1000., 0., 0.]), np.array([0., 0., 1000., 0., 0.]))
        fake = patch.object(prior, '_training', return_value=counts)
        fake.start()
        self.addCleanup(fake.stop)

    @staticmethod
    def batch(n, width):
        state = torch.zeros(n, 48, dtype=torch.int32)
        state[:, :2] = 1
        state[:, 3] = 2
        actions = torch.zeros(n, width, 36, dtype=torch.int32)
        actions[:, :, 0] = 1
        actions[:, :, 1] = 4
        return state, actions, torch.zeros(n, width)

    def test_voluntary_runner_turn_with_no_run_and_masked_singleton(self):
        state, actions, logits = self.batch(7, 3)
        state[1, 0] = 0  # Corp deciding on Runner turn.
        state[2, 1] = 0  # Runner deciding on Corp turn.
        state[3, 3] = 3  # Choice prompt.
        state[4, 24] = 10  # Encounter.
        logits[:, 2] = -torch.inf
        logits[5, 1] = -torch.inf  # Masked even though action kind is set.
        actions[:, 1, 1] = 1
        actions[6, 1, 1] = 0  # Padding cannot turn a singleton voluntary.
        expected = logits.clone()
        learner = prior.PlayPrior(self.spec, 'common', 'cpu')
        expected[0, 0] = 1.205
        self.assertTrue(torch.equal(learner(state, actions, logits), expected))

    def test_neutral_rows_duplicates_and_no_out_of_catalogue_lookup(self):
        state, actions, logits = self.batch(1, 9)
        actions[0, :, 0] = torch.tensor([1, 2, 1, 3, 4, 0, -1, 999, 1])
        actions[0, -1, 1] = 8
        offer = prior.PlayPrior(self.spec, 'offer', 'cpu')
        common = prior.PlayPrior(self.spec, 'common', 'cpu')
        # Pooled selection rate .5. Title 2's posterior is 1005/1010.
        over = 1.25*np.log(505./1005)
        expected = torch.tensor([[np.log(32.), over, np.log(32.), 0, 0, 0, 0, 0, 0]],
                                dtype=torch.float32)
        torch.testing.assert_close(offer(state, actions, logits), expected)
        expected = torch.tensor([[1.205, 1.205, 1.205, 0, 1.205, 0, 0, 0, 0]])
        torch.testing.assert_close(common(state, actions, logits), expected)

    def test_training_hook_applies_once_and_does_not_follow_weights(self):
        class Learner(torch.nn.Module):
            spec = self.spec
            device = 'cpu'

            def __init__(self):
                super().__init__()
                self.bias = torch.nn.Parameter(torch.zeros(1, 3))

            def forward(self, state, board, actions, *, hidden):
                return self.bias, board, None, hidden

        net = Learner()
        state, actions, logits = self.batch(1, 3)
        actions[:, 1:, 1] = 1
        with self.assertRaisesRegex(ValueError, 'Changed'):
            prior.install(net, 'common', expected='wrong')
        digest = prior.install(net, 'common')
        inputs = state, logits, actions
        for _ in range(2):
            out = net(*inputs, hidden=state)
            self.assertIs(out[1], logits)
            self.assertIs(out[3], state)
            torch.testing.assert_close(out[0], torch.tensor([[1.205, 0., 0.]]))
        out[0].sum().backward()
        torch.testing.assert_close(net.bias.grad, torch.ones_like(net.bias))
        evaluation = Learner()
        evaluation.load_state_dict(net.state_dict())
        torch.testing.assert_close(evaluation(*inputs, hidden=state)[0], logits)
        self.assertEqual(prior.install(evaluation, 'common', expected=digest), digest)
        torch.testing.assert_close(evaluation(*inputs, hidden=state)[0], out[0])

    def test_reuse_preserves_inputs_and_has_identity_jacobian(self):
        state, actions, logits = self.batch(2, 3)
        actions[0, 2, 1] = 1
        state[1, 0] = 0
        originals = [t.clone() for t in (state, actions, logits)]
        logits.requires_grad_(True)
        grad = torch.arange(6, dtype=torch.float32).view(2, 3)
        with torch.inference_mode():
            learner = prior.PlayPrior(self.spec, 'offer', 'cpu')
            frozen = learner(state, actions, logits)
        result = learner(state, actions, logits)
        self.assertTrue(torch.equal(result, frozen))
        (result*grad).sum().backward()
        self.assertTrue(torch.equal(logits.grad, grad))
        for x, saved in zip((state, actions, logits), originals, strict=True):
            self.assertTrue(torch.equal(x, saved))

    def test_reject_wrong_print_mapping_or_compact_schema(self):
        for change in [dict(cardIds=['b', 'a', 'c', 'd']), dict(profile='manual-compact-8-pass'),
                       dict(dimensions=dict(state=48, board=32, actions=24))]:
            with self.assertRaises(ValueError):
                prior.PlayPrior(self.spec | change, 'offer', 'cpu')


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    unittest.main()
