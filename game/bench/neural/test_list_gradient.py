"""Registration-only information boundary and checks against dense autograd."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import list_fit as fit
from list_gradient import Game, registration


def pairs(n):
    def deck(i, side):
        return dict(side=side, identity='id', format='open', cards={str(i): 2, 'common': 1})
    return [[deck(i, side) for side in ('corp', 'runner')] for i in range(n)]


def games(n):
    samples = []
    rng = torch.Generator().manual_seed(1050)
    def draw(*shape):
        return torch.randn(*shape, generator=rng)
    for i in range(n):
        samples.append(Game(draw(5), torch.tensor([2, 1, 3]), torch.tensor([i % 2, 0, i % 3]),
                            draw(6), draw(6, 5), draw(3, 5), draw(3), draw(3)))
    return samples


class RegistrationProbe(unittest.TestCase):
    def test_rolling_reader_requires_a_fully_published_window(self):
        from unittest.mock import patch
        from list_gradient import publication
        expected = ({}, {'count': 171}, 'published')
        with patch('list_gradient.sleep') as wait, patch('list_gradient.actor.published_window.read') as read:
            read.side_effect = [ValueError('Unpublished snapshot'), ValueError('Snapshot changed while reading'),
                                expected]
            self.assertIs(publication(None, None), expected)
            self.assertEqual(wait.call_count, 2)
            read.side_effect = ValueError('Different parent')
            with self.assertRaisesRegex(ValueError, 'Different parent'):
                publication(None, None)
            self.assertEqual(wait.call_count, 2)
            read.side_effect = ValueError('Unpublished snapshot')
            with self.assertRaisesRegex(ValueError, 'Unpublished snapshot'):
                publication(None, None)
            self.assertEqual(wait.call_count, 6)

    def test_public_corp_counts_only_even_with_hidden_or_invalid_nonmembers(self):
        board = torch.zeros(2, 5, 32, dtype=torch.int32)
        board[:, :, 0] = torch.tensor([1, 2, 4000, -10, 0])
        board[:, :, 1] = torch.tensor([1, 1, 2, 11, 0])
        board[:, :, 4] = torch.tensor([[3, 1, 400, 5, 70], [1, 3, 400, 5, 70]])
        cards = torch.tensor([[81., -50.], [1., 0.], [0., 4.]])
        expected = torch.tensor([[.75, 1.], [.25, 3.]])
        torch.testing.assert_close(registration(cards, board), expected)
        other = board.flip(1)
        other[..., 5:] = 170
        torch.testing.assert_close(registration(cards, other), expected)
        with self.assertRaises(ValueError):
            registration(cards, board[:, 2:])

    def test_no_repeated_deck_or_donor_crosses_fit_boundary(self):
        decks = pairs(36)
        decks[2][0] = decks[0][0]
        decks[3][1] = decks[2][1]
        decks[-1][0]['format'] = 'standard'
        (left, right), donors = fit.assignments(decks)
        self.assertTrue(any({0, 2, 3}.issubset(s) for s in (left, right)))
        self.assertEqual(sorted(left+right), list(range(35)))
        for ids in (left, right):
            for permutation in donors:
                self.assertEqual(sorted(permutation[ids]), ids)
                for i in ids:
                    self.assertNotEqual(decks[i][0]['cards'], decks[permutation[i]][0]['cards'])
        pool = torch.stack([g.pool for g in games(36)])
        base = fit.centered(decks, pool, left)
        pool[right] += 5.
        torch.testing.assert_close(fit.centered(decks, pool, left)[left], base[left])

    def test_ragged_gradient_kl_and_ratio_against_each_dense_menu(self):
        records = games(14)
        ids = [3, 0, 11, 6]
        batch = fit.Batch.make(records, ids)
        self.assertEqual(batch.owner.tolist(), [3, 3, 0, 0, 11, 11, 6, 6])
        pool = torch.stack([g.pool for g in records])
        donors = np.stack([np.roll(np.arange(14), k) for k in range(1, 9)])
        views = batch.features(pool, donors)
        grad = batch.gradient(*views)
        changes = batch.changes(grad, *views)
        scale = batch.calibrate(changes)
        kl, ratio = batch.measure(changes, scale)
        torch.testing.assert_close(kl.mean(0), torch.full_like(scale, fit.TARGET), atol=1e-9, rtol=0.)
        zeros = torch.zeros_like(grad, requires_grad=True)
        loss = 0
        k = 0
        for i in ids:
            g = records[i]
            for j, sl in [(0, slice(0, 2)), (2, slice(3, 6))]:
                views = torch.stack([pool[i], torch.ones_like(pool[i]), g.context[j],
                                     *(pool[p[i]] for p in donors)]).double()
                x = g.readout[sl, None].double()*views
                old = g.logits[sl].double().log_softmax(0)
                policy = (old[:, None]+(x*zeros).sum(-1)).log_softmax(0)
                loss = loss + g.gae[j]*policy[g.chosen[j]].sum()
                proposed = (old[:, None]+(x*grad).sum(-1)*scale).log_softmax(0)
                diff = proposed-old[:, None]
                torch.testing.assert_close(kl[k], -(old.exp()[:, None]*diff).sum(0))
                torch.testing.assert_close(ratio[k], diff[g.chosen[j]].expm1())
                k += 1
        torch.testing.assert_close(grad, torch.autograd.grad(loss, zeros)[0])

    def test_full_runner_history_ignores_answers_and_private_labels(self):
        import model
        import learning
        from test_relations import SPEC, sample
        from list_gradient import capture
        torch.manual_seed(1050)
        net = model.Policy(SPEC, width=16, depth=2).eval()
        states, boards, actions, _ = sample()
        boards[:, :2, 4] = 2

        def sequence(steps, key):
            hist = []
            for t in range(steps):
                i = 3+(t+key) % 3
                count = 1 if t % 5 == 0 else 3
                hist.append(np.concatenate(([19, count, t % count, 0], states[i].numpy(), boards[i].flatten().numpy(),
                                            actions[i, :count].flatten().numpy(), [-1]*19)).astype(np.int16))
            return hist

        short, long = sequence(9, 0), sequence(33, 2)
        wins = [dict(winner='runner'), dict(winner='corp')]
        result = capture(model, learning, net, [long, short], wins)
        with torch.inference_mode():
            h = torch.zeros(1, 16)
            one_at_a_time = []
            for row in long:
                y, _, _, h = net(*model.batch_rows([row], net.device, net.spec), h, compute_belief=False)
                one_at_a_time.append(y.flatten())
            torch.testing.assert_close(result[0].logits, torch.cat(one_at_a_time), atol=2e-6, rtol=1e-5)
        for row in long:
            row[-19:] = 17
            row[2:4] = 0, -1
        altered, = capture(model, learning, net, [long], wins[::-1])
        for attr in ('pool', 'context', 'logits', 'readout'):
            torch.testing.assert_close(getattr(result[0], attr), getattr(altered, attr), atol=2e-6, rtol=1e-5)
        self.assertFalse(torch.equal(result[0].chosen, altered.chosen))
        self.assertFalse(torch.equal(result[0].terminal, altered.terminal))

    def test_paired_intervals_cluster_transitive_repeats_across_all_learners(self):
        from list_report import clusters, coverage, summarize
        decks = pairs(28)
        decks[0][0] = decks[2][0]
        decks[2][1] = decks[4][1]
        blocks = [list(group) for group in clusters(decks)]
        self.assertIn([0, 2, 4], blocks)
        data = np.ones((4, len(decks), 4, 4))
        data[:, :, 0, 2] += 1e-6
        donors = coverage(decks, data)
        self.assertEqual(donors['no_fit_identity'], 0)
        self.assertEqual(donors['multiple_possible'], 28)
        self.assertEqual(donors['sensitivity_games'], donors['multiple_used'])
        report = summarize(decks, data, draws=50)
        self.assertEqual(report['clusters'], 26)
        self.assertEqual(report['decisions'], 112)
        for low_high in report['arms']['constant']['interval']:
            np.testing.assert_allclose(low_high, [0., 1., 0.])

    def test_held_outcome_cannot_change_its_own_ratio(self):
        decks = pairs(30)
        samples = games(30)
        before = fit.score(samples, decks)
        samples[0].gae.neg_()
        samples[0].terminal.neg_()
        after = fit.score(samples, decks)
        np.testing.assert_allclose(before[0, :, :2], after[0, :, :2])
        np.testing.assert_allclose(before[0, :, 2:], -after[0, :, 2:])
        self.assertGreater(np.abs(before[0, :, 2:]).sum(), 0)


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
