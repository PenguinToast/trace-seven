"""CPU checks for the frozen hand-copy experiment."""
import math
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copy_probe import Corrected, copies, exposure, summary


def position(seat=0, count=2):
    board = np.zeros((count + 1, 32), dtype=np.int32)
    board[:count, 0] = 8
    board[:count, 1] = 5 + seat
    board[count, 1] = 14
    state = np.zeros(48, dtype=np.int32)
    state[0] = seat
    menu = np.zeros((count + 1, 36), dtype=np.int32)
    menu[:count, :4] = [[8, 4, i+1, count+1] for i in range(count)]
    menu[count, 1] = 1
    return state, board, menu


class Frozen(torch.nn.Module):
    spec = {'version': 2}
    device = torch.device('cpu')
    width = 8

    def forward(self, state, board, actions, hidden):
        scores = (actions[:, :, 1] == 4).float() * 1.25
        return scores.masked_fill(actions[:, :, 1] == 0, -torch.inf), hidden[:, 0], board[:, :, 1], hidden


class TestCopies(unittest.TestCase):
    def test_only_interchangeable_hand_sources_for_same_destination_and_price(self):
        for seat in (0, 1):
            _, board, menu = position(seat)
            second = menu[:2].copy()
            second[:, 3:5] = (0, -1)
            moves = np.concatenate([menu, second])
            np.testing.assert_array_equal(copies(seat, board, moves), [2, 2, 1, 2, 2])
            np.testing.assert_array_equal(copies(1-seat, board, moves), np.ones(5))
            for column in (1, 2, 3, 4, 5, 6, 7, 17, 22, 24, 34):
                unique = menu.copy()
                unique[1, column] -= 1
                np.testing.assert_array_equal(copies(seat, board, unique), np.ones(3))
            for column in (0, 1, 9, 18, 28):
                changed = board.copy()
                changed[1, column] += 1
                np.testing.assert_array_equal(copies(seat, changed, menu), np.ones(3))
            # A fact attached to just one physical source changes its model inputs.
            board[2, 20] = 2
            np.testing.assert_array_equal(copies(seat, board, menu), np.ones(3))

    def test_adjustment_preserves_other_logits_memory_padding_and_single_copy_odds(self):
        policy = Frozen().eval()
        wrapped = Corrected(policy)
        hidden = torch.arange(8, dtype=torch.float32)[None, :]
        expected = torch.tensor([1.25, 0.]).softmax(0)
        for n in (1, 2, 3):
            state, board, menu = position(1, n)
            padded = np.pad(menu, ((0, 2), (0, 0)))
            inputs = [torch.from_numpy(x[None]) for x in (state, board, padded)]
            raw, *before = policy(*inputs, hidden=hidden)
            adjusted, *after = wrapped(*inputs, hidden=hidden)
            self.assertTrue(all(torch.equal(a, b) for a, b in zip(before, after, strict=True)))
            self.assertTrue(torch.equal(raw[:, n:], adjusted[:, n:]))
            torch.testing.assert_close(adjusted[:, :n], raw[:, :n] - math.log(n))
            probabilities = adjusted[0].softmax(0)
            torch.testing.assert_close(torch.stack((probabilities[:n].sum(), probabilities[n])), expected)
            self.assertTrue((probabilities[:n] > 0).all())

    def test_exposure_recovers_the_same_comparison_from_either_arm(self):
        state, board, menu = position(1, 2)
        row = np.concatenate(([3, 3, 1, -1], state, board.flatten(), menu.flatten(), [-1]*3)).astype(np.int16)
        for corrected, probabilities in [(False, [1/3]*3), (True, [.25, .25, .5])]:
            scores = np.log(probabilities)
            metrics = exposure([(row, scores[1], 0., None, scores)], 1, corrected)
            self.assertEqual((metrics['affected'], metrics['groups'], metrics['rows'], metrics['selected']),
                             (1, 1, 2, 1))
            self.assertAlmostEqual(metrics['mass_before'], 2/3)
            self.assertAlmostEqual(metrics['mass_after'], .5)
            self.assertAlmostEqual(metrics['tv'], 1/6)

    def test_transfer_uses_paired_deals_and_excludes_hard(self):
        def pair(index, opponent, changed):
            return dict(index=index, opponent=opponent, seat='runner',
                        baseline=dict(winner='corp', exposure={}),
                        corrected=dict(winner='runner' if changed else 'corp', exposure={}))
        rows = [pair(i, o, i == 0 and o != 'hard') for i in range(2)
                for o in ('hard', 'guarded', 'medium', 'past')]
        transfer = ('guarded', 'medium', 'past')
        result = summary(rows, transfer)
        self.assertEqual((result['deals'], result['games'], result['delta']), (2, 6, .5))
        self.assertAlmostEqual(result['paired95'][0], -.48)
        self.assertEqual(summary(rows, ['hard'])['delta'], 0)
        self.assertIsNone(summary(rows, ['hard'])['paired95'])
        for bad in (rows[:-1], rows + [rows[-1]]):
            with self.assertRaises(ValueError):
                summary(bad, transfer)


if __name__ == '__main__':
    unittest.main()
