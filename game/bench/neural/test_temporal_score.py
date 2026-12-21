"""CPU-only mechanism checks for the E1020 temporal screen."""
from io import BytesIO
from pathlib import Path
import struct
import sys
import unittest
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import temporal_capture as capture
import temporal_score as score


class Temporal(unittest.TestCase):
    def test_split_by_both_decks(self):
        decks = [[dict(side=side, identity=1, cards={str(i): 3}) for side in ('corp', 'runner')]
                 for i in range(432)]
        # Repeated lists cannot straddle calibration and test, even if
        # the pair and raw deck dictionary differ.
        for i, pair in enumerate(decks):
            pair[0]['cards'] = {str(i//2): 1}
            pair[1]['cards'] = {str(i//3): 2}
        ids = capture.select(decks)
        self.assertEqual(ids, capture.select(decks))
        self.assertEqual(len(ids), capture.SIZE)
        self.assertLess(max(ids), 430)
        for k in (2, 3):
            self.assertEqual(len({i//k for i in ids}), capture.SIZE)

    def test_interleaved_choices_are_not_model_inputs(self):
        frames = []
        for seat in (1, 1, 0):
            raw = struct.pack('<5h', 1, 3, -1, 0, seat)
            msg = struct.pack('<II', 0, 5) + raw
            frames.extend((struct.pack('<4I', 1, len(msg), 1, 0), msg))
        stream = capture.Capture(BytesIO(b''.join(frames)), [[2, 1, 0]], [0])
        for data in frames:
            self.assertEqual(stream.read(len(data)), data)
        corp, runner = stream.seats[0]
        self.assertEqual((corp.choices, runner.choices), ([0], [2, 1]))
        self.assertTrue(all(t[2] == -1 and t[3] == 0 for t in corp+runner))

    def test_recurrence_keeps_forced_observations_and_separate_memories(self):
        # Each model increments hidden state by a different observer-specific
        # amount. Only the final row is voluntary, just after a block boundary.
        class Net:
            spec = {}

            def __init__(self, scale):
                self.scale = scale

            def __call__(self, seats, hidden, compute_belief):
                self.assert_visible(seats, compute_belief)
                h = hidden + ((seats+1)*self.scale).reshape(-1, 16).cumsum(1)
                return h.flatten()[:, None].expand(-1, 2), h.flatten(), None, h[:, -1:]

            @staticmethod
            def assert_visible(seats, compute_belief):
                if seats.ndim != 1 or compute_belief:
                    raise ValueError('Unexpected inputs')

        def credit(seq, actor, critic):
            seq.advantages = [seq.result-float(x[1]) for x in seq.behavior]

        def sequence(rows, result, behavior):
            return SimpleNamespace(rows=rows, result=result, behavior=behavior)

        def pack(rows, device, spec):
            self.assertTrue(all(row[2:4] == [-1, 0] for row in rows))
            return (torch.tensor([row[4] for row in rows]),)

        model = SimpleNamespace(state_width=lambda net: 1, batch_rows=pack)
        learning = SimpleNamespace(Sequence=sequence, credit=credit)
        traces = [capture.History(), capture.History()]
        for seat, trace in enumerate(traces):
            trace.extend([[1, 1, -1, 0, seat]]*16 + [[1, 2, -1, 0, seat]])
            trace.choices = [0]*16 + [seat]
        nets = [Net(i) for i in (1, 2, 3)]
        labels, menus = capture.evaluate(nets, model, learning, traces, [{'winner': 'runner'}], [0])
        np.testing.assert_array_equal(menus, [[17, 34, 51]]*2 + [[34, 68, 102]]*2)
        np.testing.assert_array_equal(labels[:, 3:], [[0, -52, -52], [1, -101, -101]])

    def test_linear_trend_cancels_and_ragged_kl_recovers_lag(self):
        counts = np.array([2, 3, 2])
        c = np.array([1., 0., -1., 2., 3., 0., 1.])
        m = np.arange(len(c))**2/20
        menus = score.Menus(counts, np.column_stack([c+2*m, c+m, c]))
        np.testing.assert_allclose(menus.smooth, menus.lag, atol=1e-14)
        scale, target = menus.match(np.array([True, True, False]))
        self.assertAlmostEqual(scale, .25, places=8)
        self.assertGreater(target, 0)
        np.testing.assert_allclose(menus.total(menus.p), 1.)
        held = score.Menus(counts, np.column_stack([c+2*m, c+m, c]))
        held.smooth[-1] += 1000
        self.assertEqual((scale, target), held.match(np.array([True, True, False])))

    def test_chosen_action_and_outcome_do_not_determine_radius(self):
        n = capture.SIZE*2
        rng = np.random.default_rng(103)
        c = rng.normal(size=n*3)
        b = c + .5*rng.normal(size=len(c))
        a = 2*b-c + .2*rng.normal(size=len(c))
        logits = np.column_stack([a, b, c])
        labels = np.column_stack([np.arange(n)//2, np.arange(n)%2, np.full(n, 3),
                                  np.zeros(n), np.ones(n), np.ones(n)])
        first, x = score.totals(labels, logits)
        labels[:, 3:] = [2, -.1, -1]
        second, y = score.totals(labels, logits)
        self.assertEqual(first, second)
        self.assertFalse(np.array_equal(x, y))
        shifted = logits + np.repeat(rng.normal(size=(n, 3)), 3, axis=0)
        np.testing.assert_allclose(score.totals(labels, shifted)[1], y, atol=1e-12)
        report = score.summary([x]*4)
        self.assertEqual(report['corp']['all'], report['corp']['3e-6'])
        self.assertEqual(report['runner']['counts'], [capture.TEST]*4)
        labels[5, 3] = 3
        with self.assertRaises(ValueError):
            score.totals(labels, logits)

    def test_asymmetric_clipping_and_zero_reference(self):
        menus = score.Menus(np.array([2]*4), np.zeros((8, 3)))
        acting = np.array([0, 2, 4, 6])
        advantage = np.array([1., -1., 1., -1.])
        delta = np.array([np.log(3), 0]*2 + [0, np.log(3)]*2)
        gain, kl, clip = menus.surrogate(delta, acting, advantage)
        np.testing.assert_allclose(gain, [.2, -.5, -.5, .2])
        np.testing.assert_allclose(kl, .5*np.log(4/3))
        np.testing.assert_array_equal(clip, 1)
        for row in menus.surrogate(np.zeros_like(delta), acting, advantage):
            np.testing.assert_allclose(row, 0)


if __name__ == '__main__':
    unittest.main()
