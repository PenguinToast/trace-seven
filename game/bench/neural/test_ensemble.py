"""Independent recurrent histories and matched evaluation of frozen pairs."""
from pathlib import Path
import sys
import unittest
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ensemble_identity
from ensemble import Ensemble
from scorecard import FINAL, load
from test_scorecard import fixtures


class Member(nn.Module):
    def __init__(self, width, scores):
        super().__init__()
        self.device = torch.device('cpu')
        self.width = width
        self.spec = {'version': 2}
        self.scores = torch.tensor(scores, dtype=torch.float32)

    def forward(self, state, board, actions, hidden, *, compute_belief):
        assert not self.training and not compute_belief
        scores = self.scores.expand(len(state), -1).masked_fill(actions[:, :, 1] == 0, -torch.inf)
        return scores, hidden[:, 0], None, hidden + self.width


class PairTests(unittest.TestCase):
    @torch.inference_mode()
    def test_pooling_temperature_mask_and_separate_memory(self):
        a, b = Member(1, [4, 0, 7]), Member(2, [-1, 0, 9])
        t = .6
        state = torch.tensor([[1, 1, 0, 2], [0, 0, 0, 2], [0, 1, 0, 2]])
        hidden = torch.tensor([[3., 4., 5.], [6., 7., 8.], [9., 10., 11.]])
        actions = torch.zeros(3, 3, 2, dtype=torch.int32)
        actions[:, 0, 1] = 1
        actions[[0, 2], 1, 1] = 1
        for rule in ('logits', 'probabilities'):
            pair = Ensemble(a, b, rule, t)
            scores, values, _, memory = pair(state, None, actions, hidden)
            self.assertTrue(torch.isneginf(scores[:, 2]).all())
            self.assertEqual((scores[1] / t).softmax(0).tolist(), [1., 0., 0.])
            if rule == 'logits':
                target = ((a.scores[:2] + b.scores[:2]) / (2*t)).softmax(0)
            else:
                target = sum((m.scores[:2] / t).softmax(0) for m in (a, b)) * .5
            torch.testing.assert_close((scores[0, :2] / t).softmax(0), target)
            torch.testing.assert_close(memory, hidden + torch.tensor([1., 2., 2.]))
            torch.testing.assert_close(values, torch.tensor([3.5, 6.5, 9.5]))
            self.assertEqual(pair.disagreement()['corp_main']['choices'], 0)
            self.assertEqual(pair.disagreement()['runner_main']['different_top'], 1)
            self.assertEqual(pair.disagreement()['corp_other']['different_top'], 1)
            order = [2, 0, 1]
            _, _, _, later = pair(state[order], None, actions[order], memory[order])
            torch.testing.assert_close(later, hidden[order] + torch.tensor([2., 4., 4.]))

    def test_logs_bind_method_members_and_rival(self):
        left, right = 'a'*64, 'b'*64
        spec = ensemble_identity('logits', left, right)
        self.assertEqual(spec, ensemble_identity('logits', right, left))
        self.assertNotEqual(spec['checkpoint'], ensemble_identity('probabilities', left, right)['checkpoint'])
        rows = [dict(row, **spec) for row in fixtures(2, FINAL, cached=True)]
        load(rows, 0, 2, False)
        with self.assertRaisesRegex(ValueError, 'development ensemble'):
            load(rows, 0, 2, True)
        with self.assertRaisesRegex(ValueError, 'Mixed ensemble'):
            load([*rows[:-1], dict(rows[-1], ensemble=None)], 0, 2, False)
        with self.assertRaisesRegex(ValueError, 'Inconsistent ensemble'):
            load([dict(row, checkpoint=left) for row in rows], 0, 2, False)
        past = next(row['past'] for row in rows if row.get('past'))
        overlap = ensemble_identity('logits', left, past)
        with self.assertRaisesRegex(ValueError, 'separate from Past'):
            load([dict(row, **overlap) for row in rows], 0, 2, False)
