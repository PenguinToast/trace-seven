"""E1168. Test the random-draw instrument and the paired split without training."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import draw_slope as ds


class Instrument(unittest.TestCase):
    def test_all_discrete_atoms_center_even_with_a_vanishing_bin(self):
        # 1/16, 7/16 and 8/16 of the available integers. A tiny final
        # probability gets no integer at all. Continuous centering would fail.
        law = np.array([.04, .45, .509, .001])
        with patch.object(ds, 'BITS', 4):
            action, d, var, p = ds.instrument(np.tile(np.log(law), 16), np.full(16, 4), np.arange(16))
        expected = np.repeat(np.arange(4), [1, 7, 8, 0])
        z = np.log(law[expected])
        np.testing.assert_array_equal(action, expected)
        np.testing.assert_allclose(d, z-z.mean(), atol=1e-14)
        np.testing.assert_allclose(var, z.var())
        np.testing.assert_allclose(p, law.max())

    def test_exact_boundary_and_padding_never_choose_a_nonexistent_action(self):
        scale = 1 << 24
        lengths = np.array([1, 2, 2, 3])
        logits = np.array([7., 0., 0., 0., 0., 1., 2., 3.])
        u = np.array([scale-1, scale//2-1, scale//2, scale-1])
        action, d, var, _ = ds.instrument(logits, lengths, u)
        np.testing.assert_array_equal(action, [0, 0, 1, 2])
        np.testing.assert_array_equal(d[:3], 0.)
        np.testing.assert_array_equal(var[:3], 0.)
        with self.assertRaisesRegex(ValueError, 'Invalid Runner'):
            ds.instrument(logits, lengths, u+1)
        with self.assertRaisesRegex(ValueError, 'Invalid Runner'):
            ds.instrument(logits[:-1], lengths, u)

    def test_reconstructed_seat_stream_consumes_singletons_without_scoring_them(self):
        from actor_recurrent import PairedChoices, sampler
        methods = sampler((ds.HERE/'arena.py').read_text(encoding='utf8'))
        seed, deal = 1657, 'sustain-a-1/0/0'
        player = PairedChoices(seed, deal, [[] for _ in range(3)], methods)
        # A Corp observation and a different deal cannot consume Runner 2's draws.
        order = [(2, 'runner'), (2, 'corp'), (2, 'runner'), (0, 'runner'), (2, 'runner')]
        uniform = methods[0](order, player.streams)[[0, 2, 4]]
        np.testing.assert_array_equal(ds.draws(seed, deal, 2, 3), uniform * 2**24)
        menu = torch.tensor([2, 1, 2])
        game = SimpleNamespace(lengths=menu, logits=torch.tensor([1., 0., 0., 0., 3.]),
                               chosen=torch.tensor([0, 0, 1]), terminal=torch.tensor([1., 8., -1.]),
                               gae=torch.tensor([.25, 10., .75]))
        before = ds.measure(game, seed, deal, 2)
        d0 = (float(uniform[0] < 1/(1+np.exp(-1)))-np.ceil(2**24/(1+np.exp(-1)))/2**24)
        q = np.ceil(2**24/(1+np.exp(3)))/2**24
        d1 = 3*(q-float(uniform[2] < q))
        np.testing.assert_array_equal(before[:, ds.COUNT], [1, 1])
        np.testing.assert_allclose(before[:, ds.END], [d0, -d1], atol=1e-12)
        np.testing.assert_allclose(before[:, ds.ADV], [.25*d0, .75*d1], atol=1e-12)
        # Disagreements stay in the estimate. Changing logged indices alone
        # must change only the alignment check.
        game.chosen = torch.tensor([1, 0, 0])
        after = ds.measure(game, seed, deal, 2)
        np.testing.assert_array_equal(before[:, ds.MISS]+after[:, ds.MISS], [1, 1])
        np.testing.assert_array_equal(np.delete(before, ds.MISS, axis=1), np.delete(after, ds.MISS, axis=1))


def cohort():
    records = []
    for i, (name, slot) in enumerate((j, k) for j in ds.study.SEEDS for k in (0, 1)):
        records.append(dict(job=name, lane=f'lane{slot}', archive=str(i//2)*64,
                            marker=ds.MARKERS[i], parent=ds.PARENTS[i],
                            seed=ds.study.SEEDS[name][slot], deal=f'{name}-{slot}/0/0',
                            rate=ds.study.plan.adapter.rate(name, slot)))
    rows = np.zeros((4, ds.ORDINARY, 2, len(ds.COLUMNS)))
    rows[..., [ds.COUNT, ds.VARIABLE, ds.MASS, ds.SQUARE]] = 1.
    return records, rows


class PairedSlopes(unittest.TestCase):
    def test_same_registration_resampled_together_across_learners_and_confidence(self):
        _, rows = cohort()
        rows[..., ds.END] = ((np.arange(430) % 7)/16.)[:, None]
        shift = ((np.arange(430) % 11)/16.)
        rows[:, :, 1, ds.END] += np.array([1., -1., -1., 1.])[:, None]*shift
        rows[:, ::3, 1, ds.END] += .25
        rows[:, :, 0, ds.ADV] = .5
        for check, n in [(False, 286), (True, 144)]:
            report = ds.summarize(rows, check)
            self.assertEqual((report['registrations'], report['games']), (n, 4*n))
            groups = report['groups']
            for name in ('all', 'A', 'B'):
                effect = groups[name]['difference']
                point = .25 if check else 0.
                self.assertAlmostEqual(effect['terminal']['estimate'], point)
                np.testing.assert_allclose(effect['terminal']['ci95'], [point, point], atol=1e-14, rtol=0)
                self.assertEqual(effect['gae']['ci95'], [-.5, -.5])
            self.assertGreater(groups['lower']['difference']['terminal']['estimate'], point)
            self.assertLess(groups['higher']['difference']['terminal']['estimate'], point)

    def test_denominators_sum_before_dividing_and_uncertainty_uses_paired_ratios(self):
        _, rows = cohort()
        values = rows[0, :2]
        values[1, 1, ds.MASS] = 3.
        values[:, 1, ds.END] = [1., 0.]
        result = ds.slopes(values, np.array([[1, 1], [2, 0], [0, 2]]))
        self.assertEqual(result['difference']['terminal']['estimate'], .25)
        np.testing.assert_allclose(result['difference']['terminal']['ci95'], [.025, .975])
        values[:, 0, ds.MASS] = 0.
        with self.assertRaisesRegex(ValueError, 'No score variation'):
            ds.slopes(values, np.ones((2, 2)))

    def test_digest_receipts_rates_and_alignment_are_required(self):
        records, scores = cohort()
        with TemporaryDirectory() as tmp:
            path = Path(tmp)/'capture.npz'
            np.savez_compressed(path, design=json.dumps(ds.DESIGN), registration=ds.PAIRS,
                                records=json.dumps(records), scores=scores)
            pin = sha256(path.read_bytes()).hexdigest()
            np.testing.assert_array_equal(ds.read(path, pin), scores)
            with self.assertRaisesRegex(ValueError, 'digest'):
                ds.read(path, '0'*64)
        for key in ('parent', 'lane', 'marker', 'seed', 'deal', 'rate'):
            with patch.dict(records[2], {key: None}), self.assertRaisesRegex(ValueError, 'policy'):
                ds.validate(records, ds.PAIRS, scores)
        scores[1, :, :, ds.MISS] = 1.
        with self.assertRaisesRegex(ValueError, 'statistics'):
            ds.validate(records, ds.PAIRS, scores)


if __name__ == '__main__':
    unittest.main()
