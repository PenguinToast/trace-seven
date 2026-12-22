"""E1272. Cover masked order labels and live graph IDs on the compact PPO layout."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_stage as stage
import click_order
import plan_features
from test_future_menu import SPEC, Resident, batch, history


def fixture(smoke=True):
    sequences, results = [], []
    for game in range(2 if smoke else 432):
        winner = ('corp', 'runner')[game % 2]
        results.append(dict(i=game, winner=winner))
        for side in (0, 1):
            menus = [(22,)]
            if not side and game < 2:
                menus = [(11, 12)]
            elif side and game == 0:
                # First at offset 15, then a run prompt, a real choice, a
                # singleton and another choice. Final round has no suffix.
                menus = ([(22,), (1, 3)] + [(22,)]*13 +
                         [(1, 7), (1, 3), (3, 98), (99,), (1, 9), (1, 4)])
            elif side and (game == (1 if smoke else 429) or game >= 430):
                menus = [(1, 7), (1, 9), (1, 3)]
            seq = history(side, menus, 1 if side == game % 2 else -1)
            for i, row in enumerate(seq.rows):
                state = row[4:52]
                state[1], state[2], state[3], state[14] = 1, 1, 2, 3
                if side and game == 0:
                    state[2] = 1 if i < 2 else 2 if i < 20 else 3
                    if i == 16:
                        state[24] = 1
                    if i == 17:
                        row[2] = 0  # The logged move is the first option.
            sequences.append(seq)
    return Resident(sequences, SPEC, 16, 'cpu', beliefs=False), results


class ClickStage(unittest.TestCase):
    def test_same_predicate_as_the_frozen_offline_runner(self):
        states = np.zeros((49, 48), np.int16)
        states[:, [0, 1, 3, 14]] = [1, 1, 2, 3]
        for i in range(48):
            states[i, i] = 0 if states[i, i] else 1
        np.testing.assert_array_equal(stage.main_menu(torch.from_numpy(states)).numpy(),
                                      plan_features.main_menu(states))

    def test_cross_block_clicks_include_zero_targets_without_padding_or_prompt_leakage(self):
        cache, results = fixture()
        before = {k: v.clone() for k,v in vars(cache).items() if torch.is_tensor(v)}
        proof = stage.stage(cache, results, smoke=True)
        json.dumps(proof, allow_nan=False)
        for name, value in before.items():
            self.assertTrue(torch.equal(value, getattr(cache, name)), name)
        self.assertEqual((proof['games'], proof['lessons'], proof['rows']), (2, 0, 26))
        self.assertEqual(proof['corp'], dict(voluntary=2, eligible=0))
        self.assertEqual(proof['runner'], dict(voluntary=9, eligible=4))
        events = np.array([[2, 0, 1, 3], [16, 0, 2, 7], [18, 0, 2, 3], [20, 0, 2, 9],
                           [21, 0, 3, 4], [23, 1, 1, 7], [24, 1, 1, 9], [25, 1, 1, 3]], np.int64)
        first, delta, stats = click_order.labels(events)
        self.assertEqual(proof['stats'], stats)
        widths = np.array([r[1] for seq in cache.sequences for r in seq.rows], '<i2')
        digest = sha256(np.array([1, 21, 1, 3], '<i8').tobytes()+widths.tobytes()+events.astype('<i8').tobytes())
        self.assertEqual(proof['menus_sha256'], digest.hexdigest())
        lookup, sparse = cache.click_order
        self.assertEqual((tuple(lookup.shape), tuple(sparse.shape)), ((26,), (5, 128)))
        np.testing.assert_array_equal(lookup.nonzero().flatten().numpy(), first)
        self.assertFalse(sparse[0].any())
        np.testing.assert_array_equal(sparse[1:].numpy(), delta)
        group = batch(cache, (0, 1, 0), (1, 1, 0), (1, 0, 0))
        targets, valid = stage.gather(group)
        self.assertEqual((targets.dtype, valid.dtype, targets.requires_grad), (torch.float32, torch.bool, False))
        self.assertEqual(valid.nonzero().flatten().tolist(), [1, 15, 16])
        expected = torch.zeros((48, 128))
        expected[15, 3], expected[15, 9] = 2**-.5, -(2**-.5)
        expected[16] = -expected[15]
        torch.testing.assert_close(targets, expected)
        # The graph rewrites its IDs in place, then padding aliases a real
        # nonzero target. Neither a cached batch nor an ID-only mask works.
        group.ids.copy_(batch(cache, (0, 1, 16), (1, 0, 0), (0, 0, 0)).ids)
        cache.rows[group.ids[0], -1] = 16
        tail, mask = stage.gather(group)
        self.assertEqual(mask.nonzero().flatten().tolist(), [4])
        self.assertFalse(tail.any())
        with self.assertRaisesRegex(ValueError, 'Repeated'):
            stage.stage(cache, results, smoke=True)

    def test_last_ordinary_game_contributes_but_starters_do_not_affect_centering(self):
        cache, results = fixture(False)
        proof = stage.stage(cache, results)
        self.assertEqual((proof['games'], proof['lessons']), (432, 2))
        self.assertEqual(proof['runner'], dict(voluntary=9, eligible=4))
        self.assertEqual(proof['stats']['events'], 8)
        delta, mask = stage.gather(batch(cache, (429, 1, 0), (430, 1, 0), (431, 1, 0)))
        self.assertEqual(mask.nonzero().flatten().tolist(), [0])
        self.assertAlmostEqual(delta[0, 9].item(), 2**-.5)
        self.assertFalse(delta[1:].any())

    def test_no_eligible_games_still_gather_zeros(self):
        cache, results = fixture()
        cache.states[:, 14].zero_()
        proof = stage.stage(cache, results, smoke=True)
        self.assertEqual(proof['runner']['eligible'], 0)
        self.assertEqual(cache.click_order[1].shape, (1, 128))
        targets, keep = stage.gather(batch(cache, (0, 1, 0)))
        self.assertFalse(keep.any() or targets.any())

    def test_reject_wrong_deals_bad_packed_rows_or_missing_firsts_before_attachment(self):
        cache, results = fixture()
        with self.assertRaises(ValueError):
            stage.stage(cache, results)
        with self.assertRaises(ValueError):
            stage.stage(cache, results[::-1], smoke=True)
        for table, key, value in ((cache.states, (1, 0), 0), (cache.states, (18, 2), 1),
                                  (cache.actions, (1, 1), 128), (cache.info, (1, 2), 0),
                                  (cache.info, (1, 4), 1), (cache.info, (1, 5), 26),
                                  (cache.rows, (1, 0), 0), (cache.valid, (1, 0), False)):
            prior = table[key].item()
            table[key] = value
            with self.assertRaises(ValueError):
                stage.stage(cache, results, smoke=True)
            self.assertFalse(hasattr(cache, 'click_order'))
            table[key] = prior

        def skip_zero(events):
            first, delta, stats = click_order.labels(events)
            return first[1:], delta[1:], dict(stats, roots=len(first)-1)

        with patch.object(stage, 'labels', skip_zero), self.assertRaisesRegex(ValueError, 'coverage'):
            stage.stage(cache, results, smoke=True)
        cache.sequences[1].advantages = None
        with self.assertRaisesRegex(ValueError, 'credit'):
            stage.stage(cache, results, smoke=True)
        self.assertFalse(hasattr(cache, 'click_order'))
