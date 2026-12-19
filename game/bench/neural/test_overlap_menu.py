"""Require full coverage of the paired, concurrent E349 timing comparison."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_native_interleave import timing
from overlap_menu import REFERENCE, digest, verify
from overlap_menu_results import summarize


class OverlapMenuTest(unittest.TestCase):
    def setUp(self):
        self.order = 'menu-first'
        self.rows = []
        self.reads = [dict(forward=2, backward=2, actions=10, board=16)]*8
        for kind in ('menu', 'control'):
            trial = timing('overlap')
            trial['treatment'] = kind
            for run in trial['runs']:
                run.update(proof=dict(REFERENCE), staging=[1.1]*4, save=[.1]*4,
                           passes=[[.5, .6] for _ in range(4)], reads=self.reads.copy() if kind == 'menu' else [])
            if kind == 'control':
                for k in ('start', 'end', 'unix_start', 'unix_end'):
                    trial[k] += 40
                for run in trial['runs']:
                    for event in run['events']:
                        event['clock'] += 40
            self.rows.append(trial)
        reads = patch('overlap_menu.READS', digest(self.reads))
        reads.start()
        self.addCleanup(reads.stop)

    def test_full_signature_and_joint_wall(self):
        marker = dict(order=self.order, cpu_smoke=False, verified=verify(self.rows, self.order))
        with patch('overlap_menu_results.slot_load', return_value=dict(sampled_s=35)), \
                patch('overlap_menu_results.phase_load', return_value={}):
            result = summarize([*self.rows, marker], self.order, 1, None)
            self.assertAlmostEqual(result['arms']['menu']['ppo_s'], 8.8)
            self.assertEqual(result['arms']['menu']['games_h'], 345600)
            marker['cpu_smoke'] = True
            with self.assertRaises(RuntimeError):
                summarize([*self.rows, marker], self.order, 1, None)

    def test_reject_partial_gradients_changed_state_or_hidden_waits_in_ppo(self):
        for kind, field, value in ((0, 'reads', self.reads[:-1]), (1, 'reads', self.reads),
                                   (0, 'proof', dict(REFERENCE, complete='0'*64)),
                                   (1, 'proof', dict(REFERENCE, historical='0'*64)),
                                   (1, 'staging', [.1]*4), (0, 'passes', [[2., 1.]]*4)):
            rows = deepcopy(self.rows)
            rows[kind]['runs'][1][field] = value
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                verify(rows, self.order)
