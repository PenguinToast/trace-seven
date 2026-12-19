"""Evidence requirements for the guarded board trial."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import board_trial
from board_plan import read_trial


class BoardTrial(unittest.TestCase):
    def test_actual_training_dispatch_cannot_silently_use_all_wide_batches(self):
        counts = board_trial.COVERAGE
        board_trial.coverage(counts, False)
        for changes in (dict(wide=0), dict(joint_slots=0, stock_slots=160070368),
                        dict(narrow=0, wide=1408), dict(narrow=1236, wide=172)):
            with self.subTest(changes=changes), self.assertRaises(RuntimeError):
                board_trial.coverage(dict(counts, **changes), False)

    def test_catalogue_results_require_their_own_gpu_proof(self):
        from bag_plan import BAGS
        with patch('board_plan.summarize') as checked:
            for proof in (board_trial.PROOF, dict(BAGS.proof, device='cpu'), dict(BAGS.proof, position_bits=17)):
                with self.assertRaises(ValueError):
                    read_trial([proof, 1, 2, 3], 'menu-first', 1, 'path', BAGS)
            checked.assert_not_called()
            checked.return_value = dict(arms=dict(control=1, menu=2))
            summary = read_trial([BAGS.proof, 1, 2, 3], 'menu-first', 1, 'path', BAGS)
            self.assertEqual(summary, dict(arms=dict(control=1, bags=2), order='bags-first'))

    def test_require_device_preflight_before_accepting_original_evidence(self):
        with patch('board_plan.summarize') as checked:
            for preflight in (None, dict(board_trial.PROOF, device='cpu'), dict(board_trial.PROOF, guard=33),
                              dict(board_trial.PROOF, precision=['fp32'])):
                rows = [1, 2, 3] if preflight is None else [preflight, 1, 2, 3]
                with self.assertRaises(ValueError):
                    read_trial(rows, 'menu-first', 1, 'path')
            checked.assert_not_called()
            checked.return_value = dict(arms=dict(control=1, menu=2))
            summary = read_trial([board_trial.PROOF, 1, 2, 3], 'menu-first', 1, 'path')
            checked.assert_called_once_with([1, 2, 3], 'menu-first', 1, 'path')
            self.assertEqual(summary, dict(arms=dict(control=1, joint=2), order='joint-first'))
