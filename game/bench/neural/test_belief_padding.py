"""Compare actual masked PPO updates including gradients before clipping."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from belief_padding import capture_update, masked_update
from model import Policy
from resident import Resident
from test_belief_loss import SPEC, learner
from test_pack_readout import rollout


def fixture(width=16):
    sequences, blocks = rollout()
    for seq in sequences:
        seq.behavior = [(p, v, np.resize(h, width)) for p, v, h in seq.behavior]
    # Give a subset of rows a prior, an extra hidden card with a positive
    # label, and duplicate links. Shorter rows require real board padding.
    runner = sequences[1]
    for i in (0, 1, 4):
        row = runner.rows[i]
        extra = np.zeros((2, 32), dtype=np.int16)
        extra[:, 1] = [16, 22]
        extra[0, 21] = 3
        extra[1, 3] = 4
        runner.rows[i] = np.concatenate((row[:180], extra.ravel(), row[180:], np.array([1, -1], np.int16)))
        runner.rows[i][0] = 6
    return Resident(sequences, SPEC, 3, 'cpu'), blocks


class PaddingProof(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_two_updates_including_short_tails_and_live_print_zero(self):
        cache, blocks = fixture(192)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(17)
            net = Policy(SPEC, width=192, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=True)
        padded, other = deepcopy((net, opt))
        for number, group in enumerate((blocks, blocks[::-1]), 1):
            (state, board, actions), _, targets, _, _, _, labels = cache.gather(group, 3, True)
            self.assertEqual(int(targets[:, 1].sum()), 9)
            self.assertTrue((labels[targets[:, 1] == 0] == -1).all())
            self.assertTrue(((board[:, :, 0] == 0) & (labels == 1)).any())
            self.assertTrue(((actions[:, :, 0] == 0) & (actions[:, :, 1] == 1)).any())
            ref, _ = capture_update(net, opt, group, cache, candidate=False)
            trial, indices = capture_update(padded, other, group, cache, candidate=True)
            # Check that the treatment actually spread both tables, and never
            # redirected hidden cards or legal design-less actions.
            dummy = torch.arange(len(state))[:, None] % 128 + len(net.design.weight)
            for table in (board, actions):
                self.assertTrue((table[:, :, 1] == 0).any())
                want = torch.where(table[:, :, 1] == 0, dummy, table[:, :, 0])
                self.assertTrue(any(torch.equal(saved, want) for saved in indices))
            torch.testing.assert_close(trial, ref, rtol=0, atol=0)
            grads = trial[2]
            self.assertTrue(grads['design.weight'][0].abs().sum() > 0)
            self.assertTrue((grads['belief_scores'][labels < 0] == 0).all())
            self.assertTrue((grads['belief_scores'][labels == 1] != 0).all())
            torch.testing.assert_close(net.state_dict(), padded.state_dict(), rtol=0, atol=0)
            torch.testing.assert_close(opt.state_dict(), other.state_dict(), rtol=0, atol=0)
            self.assertEqual(int(other.state[padded.belief[-1].bias]['step']), number)
            for left, right in zip(net.parameters(), padded.parameters(), strict=True):
                torch.testing.assert_close(left.grad, right.grad, rtol=0, atol=0)
            self.assertEqual(padded._index_mode, 'dense')
            self.assertNotIn('forward', vars(padded))

    def test_practice_only_skips_belief_moments(self):
        cache, blocks = fixture()
        net, opt = learner()
        masked_update(net, opt, blocks, cache)
        params = list(net.belief.parameters())
        before = deepcopy([(p, opt.state[p]) for p in params])
        for seq in cache.sequences:
            for row in seq.rows:
                row[-int(row[0]):] = -1
        practice = Resident(cache.sequences, SPEC, 3, 'cpu')
        masked_update(net, opt, blocks, practice)
        self.assertTrue(all(p.grad is None for p in params))
        torch.testing.assert_close(before, [(p, opt.state[p]) for p in params], rtol=0, atol=0)

    def test_invalid_padding_or_cross_row_references_fail_before_step(self):
        for name, key, value in (('labels', 0, 1), ('board', (1, 1), 0), ('actions', (1, 1), 0),
                                 ('board', (1, 20), 5), ('actions', (1, 3), 5)):
            with self.subTest(name=name, key=key):
                cache, blocks = fixture()
                getattr(cache, name)[key] = value
                net, opt = learner()
                with self.assertRaises(ValueError):
                    masked_update(net, opt, blocks, cache)
                self.assertFalse(opt.state)
                self.assertEqual(net._index_mode, 'dense')
                self.assertNotIn('forward', vars(net))


if __name__ == '__main__':
    unittest.main()
