"""E1278. Matched recurrent graphs and ordinary multi-turn coverage."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import unroll_memory as memory
from test_future_menu import SPEC, Resident, history
from turn_gradient import spans


def paired_histories(ordinary=True):
    sequences = []
    for game in range(432 if ordinary else 2):
        # First history crosses both 16 and 64. A one-main round may be a
        # predecessor. Rounds 2 and 4 are separated by an empty round.
        events = ({5: 1, 15: 2, 16: 2, 48: 4, 49: 4, 63: 5, 64: 5, 65: 6, 66: 6, 67: 7, 68: 7}
                  if game == 0 else {0: 8, 1: 8} if game == 1 or game >= 430 else {})
        corp = history(0, [(4, 5)] * 3, -1)
        menus = [(1, 7) if i in events or i == 24 else (1,) for i in range(max(events, default=0) + 1)]
        runner = history(1, menus, 1)
        turn = 1
        for i, row in enumerate(runner.rows):
            turn = events.get(i, turn)
            state = row[4:52]
            state[1], state[2], state[3], state[14] = 1, turn, 2, 3
            state[24] = i == 24
        sequences.extend((corp, runner))
    return Resident(sequences, SPEC, 16, 'cpu', beliefs=False)


class Unroll(unittest.TestCase):
    def test_runner_reach_matches_whole_game_reference_before_padding(self):
        for ordinary in (False, True):
            cache = paired_histories(ordinary)
            expected = [r for seq in cache.sequences[1:4:2] for r in spans(seq.rows)]
            self.assertEqual(len(expected), 6)
            result = memory.reach(cache)
            self.assertEqual(result['games'], 430 if ordinary else 2)
            self.assertEqual(result['main'], 13)
            self.assertEqual(result['rounds'], 6)
            self.assertEqual(result['pairs'], 4)
            for length in (16, 64):
                self.assertEqual(result['same'+str(length)],
                                 sum(i//length == j//length for i, j, _ in expected))
                self.assertEqual(result['pair'+str(length)],
                                 sum(i//length == k//length for i, _, k in expected if k is not None))
            self.assertEqual((result['pair16'], result['pair64']), (1, 2))
            if ordinary:
                # Both final games are lessons. Their choices cannot affect the commitment.
                cache.states[-5:-1, 24] = 1
                self.assertEqual(memory.reach(cache), result)
            cache.states[:, 24] = 1
            blank = memory.reach(cache)
            self.assertTrue(all(v == 0 for k, v in blank.items() if k not in ('games', 'sha256')))
            self.assertNotEqual(blank['sha256'], result['sha256'])

    def test_packing_and_reach_unchanged_between_short_and_long(self):
        cache = paired_histories(False)
        layouts = [memory.Layout(cache, cache.sequences, enabled) for enabled in (False, True)]
        self.assertEqual(layouts[0].reach, layouts[1].reach)
        for seed in (1, 2):
            stats = []
            for layout in layouts:
                groups = layout.order(cache.sequences, 16, 1024, np.random.default_rng(seed), bucket=True)
                stats.append(layout.stats(len(groups)))
            short, long = stats
            self.assertEqual(short['cuts'], short['joins'])
            self.assertGreater(short['cuts'], 0)
            self.assertEqual(long, dict(short, cuts=0))

    def test_64_step_derivatives_cross_rounds_without_crossing_seats_or_bundles(self):
        with torch.random.fork_rng():
            torch.manual_seed(1278)
            gru = torch.nn.GRU(8, 8, batch_first=True)
            # Six contiguous Runner blocks cross a bundle boundary. Two Corp
            # blocks follow. Padding the final quartet must not link the seats.
            join = torch.tensor([False, True, True, True, False, True, False, False, False])
            n = len(join)
            state = torch.zeros(n*16, 48, dtype=torch.int16)
            state[:96, 0] = 1
            state[:, 2] = torch.arange(n*16) // 9
            x = torch.randn(n, 16, 8, requires_grad=True)
            h = torch.randn(1, n, 8)
            weights = torch.randn_like(x)
            outputs = []
            for enabled in (False, True):
                mask = memory.masks(state, join, enabled)
                self.assertEqual(torch.where(mask.flatten())[0].tolist(),
                                 [] if enabled else [16, 32, 48, 80])
                y, final = memory.recurrent(gru, x, h, mask, join)
                reference = []
                for b in range(n):
                    if not join[b]:
                        z = h[:, b:b+1]
                    elif not enabled:
                        z = z.detach()
                    out, z = gru(x[b:b+1], z)
                    reference.append(out)
                expected = torch.cat(reference)
                torch.testing.assert_close(y, expected)
                torch.testing.assert_close(final[0], expected[:, -1])
                grad = torch.autograd.grad(y[3, 15].sum(), x, retain_graph=True)[0]
                self.assertEqual(bool(grad[0, 0].abs().sum()), enabled)
                stop = torch.autograd.grad(y[4, 0].sum() + y[7, 0].sum(), x, retain_graph=True)[0]
                self.assertFalse(stop[[0, 1, 2, 3, 6]].count_nonzero())
                variables = (x, *gru.parameters())
                for actual, ref in zip(torch.autograd.grad(y, variables, weights),
                                       torch.autograd.grad(expected, variables, weights), strict=True):
                    torch.testing.assert_close(actual, ref, atol=1e-5, rtol=1e-4)
                outputs.append(y)
            self.assertTrue(torch.equal(*outputs))


if __name__ == '__main__':
    unittest.main()
