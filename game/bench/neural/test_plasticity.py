"""Guard the common fit targets and the public training input boundary."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plasticity as probe


class AdaptationTest(unittest.TestCase):
    def test_no_label_tail_and_no_cross_seat_capture(self):
        words = np.zeros(52+32+2*36+7, dtype='<i2')
        words[:5] = (1, 2, -1, 0, 1)
        baseline = probe.data.visible(words.tobytes(), 1)
        words[-7:] = 37
        np.testing.assert_array_equal(baseline, probe.data.visible(words.tobytes(), 1))
        self.assertEqual(len(baseline), len(words)-7)
        with self.assertRaises(ValueError):
            probe.data.visible(words.tobytes(), 0)
        words[2] = 0
        with self.assertRaises(ValueError):
            probe.data.visible(words.tobytes(), 1)

    def test_no_logit_offset_or_padding_signal(self):
        legal = torch.tensor([[True, True, False], [True, False, False]])
        x = torch.tensor([[2., 7., float('-inf')], [1., -10., -1.]], requires_grad=True)
        pred = probe.centered(x, legal)
        torch.testing.assert_close(pred, torch.tensor([[-2.5, 2.5, 0.], [0., 0., 0.]]))
        torch.testing.assert_close(pred, probe.centered(x+torch.tensor([[3.], [-4.]]), legal))
        pred.square().sum().backward()
        self.assertTrue((x.grad[~legal] == 0.).all())

    def test_difficulty_calibration_never_uses_scoring_examples(self):
        seat = torch.tensor([0, 0, 1, 1])
        legal = torch.ones(4, 2, dtype=torch.bool)
        groups = [probe.Batch((), seat, legal, legal.all(1)) for _ in range(probe.FIT*2)]
        score = torch.tensor([[1., -1.], [-2., 2.], [-1., 1.], [-3., 3.]])
        value = torch.tensor([1., 2., -1., 3.])
        with patch.object(probe.model, 'Policy'), patch.object(probe, 'outputs') as predict:
            predict.return_value = score, value
            original = probe.target(None, groups, 0)
            predict.side_effect = ([(score, value)]*probe.FIT + [(score*100, value-100)]*probe.FIT)
            changed = probe.target(None, groups, 0)
        for i in range(probe.FIT):
            torch.testing.assert_close(original[i], changed[i])
            loss = probe.mean_seats(probe.errors(changed[i], groups[i]), groups[i])
            torch.testing.assert_close(loss, torch.full((2, 2), probe.RMS**2))
        self.assertFalse(torch.equal(original[-1][1], changed[-1][1]))


if __name__ == '__main__':
    unittest.main()
