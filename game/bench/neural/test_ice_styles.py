"""The frozen opponent can change ICE placement without changing the price or the card."""
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from model import schema
from styles import IceStyles, SITES, check_ice_style, ice_assignment, ice_prevalence
from test_arena import Counter


SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36),
            cardIds=['tithe', 'offworld_office'])
JOB = dict(index=9, corp='past', runner='net')


def menu():
    # Two physical copies, different prices, a new remote, an agenda play
    # and an ability. The site order deliberately differs from board order.
    row = np.zeros(52 + 7 * 32 + 13 * 36 + 7, dtype=np.int16)
    row[:8] = 7, 13, 0, 0, 0, 0, 1, 2
    board = row[52:276].reshape(7, 32)
    board[:3, :2] = [[1, 5], [1, 5], [2, 5]]
    for i, site in enumerate((3, 1, 4, 2), 3):
        board[i, 1:3] = 14, site
        board[i, 9+site] = 1
    board[3, 5] = 1
    choices = row[276:-7].reshape(13, 36)
    choices[:, :5] = [
        [1, 4, 1, 4, 3], [1, 4, 1, 5, 1], [1, 4, 1, 0, -1],
        [1, 4, 2, 7, 2], [1, 4, 2, 6, 4],
        [1, 4, 1, 6, 4], [1, 4, 1, 7, 2],
        [1, 4, 1, 6, 4], [1, 4, 1, 6, 4], [1, 4, 1, 6, 4],
        [2, 4, 3, 6, 4], [1, 8, 1, 5, 1], [1, 4, 0, 6, 4],
    ]
    choices[5:7, 5] = 2
    choices[7, 6] = choices[8, 7] = choices[9, 34] = 1
    return row


class IceStyleTest(unittest.TestCase):
    def test_mass_by_source_and_quote_with_duplicate_titles(self):
        pilot = SimpleNamespace(spec=SPEC)
        style = IceStyles(pilot, [JOB], 'test', 3.)
        row = menu()
        logp = np.array([[-2., -3., -1., -5., -2., -700., -702.] + [-3.] * 6 + [-np.inf]], dtype=np.float32)
        original = logp.copy()
        changed = style.adjust(logp, [(0, 'corp')], [row])[0]
        ranks = ice_assignment('test', JOB['index'])
        for i, j in [(0, 3), (3, 5), (5, 7)]:
            self.assertAlmostEqual(np.logaddexp.reduce(logp[0, i:j]), np.logaddexp.reduce(changed[i:j]), places=4)
            self.assertFalse(np.array_equal(changed[i:j], logp[0, i:j]))
        self.assertAlmostEqual(changed[0] - changed[1], logp[0, 0] - logp[0, 1] + ranks[2] - ranks[0], places=5)
        np.testing.assert_array_equal(changed[7:], logp[0, 7:])
        np.testing.assert_array_equal(logp, original)
        # Future labels and recorded answers never alter the distribution.
        row[-7:] = 1
        row[2:4] = 7, -1
        np.testing.assert_array_equal(changed, style.adjust(logp, [(0, 'corp')], [row])[0])

    def test_deterministic_scope_by_deal_regardless_of_batch_order(self):
        jobs = [JOB, dict(JOB, practice=True), dict(JOB, corp='net'), dict(JOB, index=18)]
        seats = [(0, 'corp'), (1, 'corp'), (2, 'corp'), (0, 'runner'), (3, 'corp')]
        logp = np.full((5, 13), -np.log(13.), dtype=np.float32)
        pilot = SimpleNamespace(spec=SPEC)
        changed = IceStyles(pilot, jobs, 'test', 2.).adjust(logp, seats, [menu()]*5)
        np.testing.assert_array_equal(changed[1:4], logp[1:4])
        rev = [(3-i, side) for i, side in seats[::-1]]
        again = IceStyles(pilot, jobs[::-1], 'test', 2.).adjust(logp[::-1], rev, [menu()]*5)
        np.testing.assert_array_equal(changed, again[::-1])
        self.assertFalse(np.array_equal(changed[0], changed[4]))

    def test_neural_ancestry_and_training_only(self):
        scratch = dict(metadata=dict(teacher_free=True))
        imitation = dict(metadata=dict(teacher_free=False))
        for lineage in (scratch, imitation):
            check_ice_style(1., 0., 'league', lineage, lineage)
        for other in (None, {}, imitation):
            with self.assertRaises(ValueError):
                check_ice_style(1., 0., 'past', scratch, other)
        for amount, prior, opponent in [(1., 1., 'past'), (1., 0., 'medium'), (np.nan, 0., 'league')]:
            with self.assertRaises(ValueError):
                check_ice_style(amount, prior, opponent, scratch, scratch)
        with self.assertRaisesRegex(ValueError, 'training'):
            play(dict(pastIceStyle=1.), [JOB], dict(net=Counter(SPEC), past=Counter(SPEC)), True)
        with self.assertRaisesRegex(ValueError, 'neural'):
            IceStyles(Counter(SPEC), [dict(JOB, corp='medium')], 'test', 2.)

    def test_profile_counts_legal_run_targets_and_selected_defense(self):
        row = menu()
        row[4:6] = 1
        actions = row[276:-7].reshape(13, 36)
        actions[:2, 1] = 3
        row[2] = 0
        seq = SimpleNamespace(rows=[row], result=1)
        groups = ice_prevalence([(0, seq)], [JOB], 'test', SPEC)
        servers = groups[SITES[ice_assignment('test', 9).index(3)]]['servers']
        self.assertEqual(servers['archives'], dict(offered=1, defended=1, chosen=1, chosen_defended=1))
        self.assertEqual(servers['hq'], dict(offered=1, defended=0, chosen=0, chosen_defended=0))

    def test_actual_legal_ice_quotes_reach_frozen_sampler_only(self):
        torch.set_num_threads(1)
        spec = schema(2)
        pilots = dict(net=Counter(spec), past=Counter(spec).eval())
        changed = []
        adjust = IceStyles.adjust

        def observe(style, logp, seats, rows):
            tilted = adjust(style, logp, seats, rows)
            for k in np.flatnonzero((logp != tilted).any(axis=1)):
                changed.append(seats[k])
                self.assertAlmostEqual(np.exp(logp[k]).sum(), np.exp(tilted[k]).sum(), places=5)
            return tilted

        config = dict(pool='starter', seed='ice-style', parallel=2, maxSteps=1200, pastIceStyle=2.)
        with patch.object(IceStyles, 'adjust', observe):
            _, trajectories = play(config, [JOB, dict(JOB, corp='net', runner='past')], pilots, True, record=True)
        self.assertEqual(set(changed), {(0, 'corp')})
        self.assertTrue(trajectories)
        for seq in trajectories:
            for row, old_logp, *_ in seq:
                self.assertAlmostEqual(old_logp, -np.log(int(row[1])), places=5)
