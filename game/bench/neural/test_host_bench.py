"""CPU staging must not change credited targets, histories or learner bytes."""
import hashlib
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from host_bench import PackedHost, trial
from learning import credit
from resident import Resident
from test_belief_loss import SPEC, seat


class HostPackTest(unittest.TestCase):
    def test_short_tail_and_singleton_keep_exact_state_successors_and_bytes(self):
        corp, runner = seat(0), seat(1)
        runner.rows = runner.rows[:1]
        runner.behavior = runner.behavior[:1]
        credit(runner, .8, .95)
        row = corp.rows[2]
        # Increase one board and give its label a distinctive sentinel.
        corp.rows[2] = np.concatenate((row[:180], np.arange(32, dtype=np.int16),
                                       row[180:], np.array([245], np.int16)))
        corp.rows[2][0] += 1
        sequences = [corp, runner]
        data = sequences, SPEC, 3, b'seed'
        self.assertEqual(trial(data, True)[1], trial(data, False)[1])
        old = Resident(sequences, SPEC, 3, 'cpu', beliefs=False)
        staged = PackedHost(sequences, SPEC, 3, hashlib.sha256())
        for blocks in ([(corp, 3), (runner, 0), (corp, 0)], [(runner, 0)]):
            torch.testing.assert_close(staged.gather(blocks, 3, False), old.gather(blocks, 3, False),
                                       rtol=0, atol=0, check_stride=True)

    def test_rejects_wrong_per_row_lengths_even_when_total_is_correct(self):
        seq = seat(0)
        seq.rows[0], seq.rows[1] = seq.rows[0][:-1], np.append(seq.rows[1], np.int16(-1))
        with self.assertRaisesRegex(ValueError, 'Incompatible PPO row'):
            PackedHost([seq], SPEC, 3, hashlib.sha256())

    def test_rejects_choice_pointing_to_padding(self):
        seq = seat(0)
        seq.rows[3][2] = seq.rows[3][1]
        with self.assertRaisesRegex(ValueError, 'Invalid action index'):
            PackedHost([seq], SPEC, 3, hashlib.sha256())
