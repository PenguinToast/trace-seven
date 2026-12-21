"""E899. Test the label clock using the compact v2 resident layout, on CPU."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import future_menu as future
from learning import Sequence, credit
from resident import Resident


SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36))


def history(side, menus, outcome):
    rows, behavior = [], []
    for kinds in menus:
        n = len(kinds)
        row = np.zeros(52 + 33 + n*36, dtype=np.int16)
        row[:5] = [1, n, n-1, 0, side]
        row[84:-1].reshape(n, 36)[:, 1] = kinds
        row[-1] = -1  # no supervised hidden card
        rows.append(row)
        behavior.append((-np.log(n), .1, np.zeros(192, dtype=np.float32)))
    rows[-1][3] = outcome
    seq = Sequence(rows, outcome, behavior)
    credit(seq, .8, .95)
    return seq


def fixture(deals):
    sequences, results = [], []
    for game in range(432):
        winner = ('corp', 'runner')[game % 2]
        results.append(dict(i=game, winner=winner))
        for side in (0, 1):
            menus = deals.get((game, side), [(22,)])
            sequences.append(history(side, menus, 1 if side == game % 2 else -1))
    return Resident(sequences, SPEC, 16, 'cpu', beliefs=False), results


def batch(cache, *blocks):
    ids = [cache.index[id(cache.sequences[2*game+side]), start] for game, side, start in blocks]
    return SimpleNamespace(cache=cache, ids=torch.tensor(ids))


class FutureMenuTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_voluntary_clock_crosses_blocks_and_counts_a_kind_only_once(self):
        # From row 15, four later opportunities cross a block and two singletons.
        menus = [(1, 127)] + [(22,)]*14 + [(3, 3), (2,), (3, 4, 4), (4, 7),
                                           (8,), (3, 7), (7, 127), (22,)]
        cache, results = fixture({(0, 1): menus, (1, 0): [(11, 12)]*5})
        before = {k: v.clone() for k, v in vars(cache).items() if torch.is_tensor(v)}
        receipt = future.stage(cache, results)
        self.assertEqual(receipt['runner'], dict(voluntary=6, eligible=2))
        self.assertEqual(receipt['corp'], dict(voluntary=5, eligible=1))
        for name, value in before.items():
            self.assertTrue(torch.equal(value, getattr(cache, name)), name)
        group = batch(cache, (0, 1, 0), (1, 0, 0))
        delta, eligible = future.gather(group)
        self.assertEqual(delta.dtype, torch.float32)
        self.assertEqual(eligible.dtype, torch.bool)
        self.assertFalse(delta.requires_grad)
        self.assertEqual(eligible.nonzero().flatten().tolist(), [0, 15, 16])
        expected = torch.zeros(32, 128)
        expected[0, [1, 3, 4, 7, 127]] = torch.tensor([-369., 289., 180., 144., -369.])/369
        expected[15, [3, 4, 7, 127]] = torch.tensor([-164., 225., 244., 64.])/369
        # The unchanged Corp menu is an eligible all-zero target.
        torch.testing.assert_close(delta, expected, atol=1e-7, rtol=0)
        # The independent offline forecast diagnostic uses whole seat histories.
        from future_capture import targets
        index, labels = targets(cache.sequences[1].rows)
        self.assertEqual(index.tolist(), [0, 15])
        torch.testing.assert_close(torch.from_numpy(labels).float()/future.TOTAL, delta[index])
        # CUDA replay changes the existing IDs in place. A cached gather
        # would put row 15 back into this batch even though it is absent.
        group.ids.copy_(batch(cache, (0, 1, 16), (1, 0, 0)).ids)
        tail, keep = future.gather(group)
        self.assertEqual(keep.nonzero().flatten().tolist(), [16])
        self.assertFalse(tail.any())
        # A padded row must remain masked even when it aliases a valid source.
        cache.rows[group.ids[0], -1] = cache.rows[0, 0] + 1
        tail, keep = future.gather(group)
        self.assertFalse(keep[15])
        self.assertFalse(tail[15].any())

    def test_full_coverage_excludes_lessons_short_tails_and_other_histories(self):
        # The boundary between the last ordinary and first lesson is ordinal
        # 430. Vary the same kinds by seat, dwell on forced prompts and end
        # some histories one decision short of the four-future threshold.
        rng = np.random.default_rng(899)
        deals = {}
        for game in range(432):
            for side in (0, 1):
                size = 5 + (game+side) % 19
                menus = [tuple(rng.integers(1, 128, size=rng.integers(1, 5))) for _ in range(size)]
                if game >= 429:
                    menus = [(3, 4), (4, 5)]*4
                deals[game, side] = menus
        cache, results = fixture(deals)
        proof = future.stage(cache, results)
        blocks = [(g, s, start) for (g, s), menus in deals.items() for start in range(0, len(menus), 16)]
        rng.shuffle(blocks)
        delta, mask = future.gather(batch(cache, *blocks))
        expected = np.zeros(delta.shape, dtype=np.float32)
        eligible = np.zeros(len(mask), dtype=bool)
        for i, (game, side, start) in enumerate(blocks):
            menus = deals[game, side]
            if game >= 430:
                continue
            picks = [j for j, menu in enumerate(menus) if len(menu) > 1]
            for t, j in enumerate(picks[:-4]):
                if not start <= j < start+16:
                    continue
                row = i*16+j-start
                eligible[row] = True
                expected[row, list(set(menus[j]))] = -1.
                for h in range(4):
                    expected[row, list(set(menus[picks[t+h+1]]))] += .8**h / sum(.8**k for k in range(4))
        np.testing.assert_array_equal(mask.numpy(), eligible)
        np.testing.assert_allclose(delta.numpy(), expected, atol=1e-7, rtol=0)
        self.assertEqual(proof['corp']['eligible']+proof['runner']['eligible'], eligible.sum())

    def test_no_future_rows_and_incomplete_or_corrupt_inputs(self):
        cache, results = fixture({(1, 1): [(4, 4)]*4})
        future.stage(cache, results)
        delta, mask = future.gather(batch(cache, (1, 1, 0)))
        self.assertFalse(mask.any())
        self.assertFalse(delta.any())
        with self.assertRaises(ValueError):
            future.stage(cache, results)
        cache, results = fixture({(1, 1): [(4, 4)]*4})
        for bad in (results[:-1], results[::-1], [dict(i=0, winner=None), *results[1:]]):
            with self.assertRaises(ValueError):
                future.stage(cache, bad)
        for table, address, value in ((cache.states, (0, 0), 1), (cache.actions, (1, 1), 0),
                                      (cache.actions, (2, 1), 128), (cache.info, (1, 2), 4),
                                      (cache.info, (0, 4), 1), (cache.info, (0, 5), 1)):
            old = table[address].item()
            table[address] = value
            with self.assertRaises(ValueError):
                future.stage(cache, results)
            self.assertFalse(hasattr(cache, 'future_menu'))
            table[address] = old
        cache.sequences[0].advantages = None
        with self.assertRaises(ValueError):
            future.stage(cache, results)


if __name__ == '__main__':
    unittest.main()
