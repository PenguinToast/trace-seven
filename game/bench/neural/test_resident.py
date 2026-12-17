"""Staging must preserve sequence boundaries, labels, padding and optimizer steps."""
from copy import deepcopy
import random
from types import SimpleNamespace
import unittest

import numpy as np
import torch

from learning import _host_batch, credit, epoch
from resident import Resident
from test_belief_loss import SPEC, learner, seat


class ResidentTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_mixed_blocks_and_moves_match_host(self):
        net, _ = learner()
        one, two = seat(0, False), seat(1)
        row = two.rows[3]
        # A larger projected board in only one block, no extra labels.
        two.rows[3] = np.concatenate((row[:180], np.zeros(32, np.int16), row[180:], row[-2:-1]))
        two.rows[3][0] += 1
        cache = Resident([one, two], SPEC, 3, 'cpu')
        for blocks in [[(two, 3), (one, 0), (two, 0)], [(one, 3)]]:
            ref = _host_batch(net, blocks, 3, True, True)
            got = cache.gather(blocks, 3, True)
            torch.testing.assert_close(ref, got, rtol=0, atol=0, check_stride=True)
        self.assertIsNone(cache.gather([(two, 0)], 3, False)[-1])
        with self.assertRaises(ValueError):
            cache.gather([(two, 0)], 4, True)

    def test_same_gradients_and_optimizer_through_shuffled_epochs(self):
        for mode in ('shared', 'none', 'detached'):
            a, oa = learner()
            b, ob = deepcopy((a, oa))
            seqs = [seat(0), seat(1), seat(1, False)]
            seqs[-1].rows = seqs[-1].rows[:1]
            seqs[-1].behavior = seqs[-1].behavior[:1]
            credit(seqs[-1], .8, .95)
            cache = Resident(seqs, SPEC, 3, 'cpu')
            args = SimpleNamespace(length=3, batch=6, entropy=.003, kl_penalty=.2, belief_mode=mode)
            for seed in (1, 2):
                expected = epoch(a, oa, seqs, args, random.Random(seed), rl=True)
                actual = epoch(b, ob, seqs, args, random.Random(seed), rl=True, resident=cache)
                self.assertEqual(expected, actual)
                torch.testing.assert_close(a.state_dict(), b.state_dict(), rtol=0, atol=0)
                torch.testing.assert_close(oa.state_dict(), ob.state_dict(), rtol=0, atol=0)
