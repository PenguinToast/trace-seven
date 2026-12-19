"""CPU safeguards for the optional source join across the E428 learner."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import join_learner
import join_probe


class LearnerJoin(unittest.TestCase):
    def test_read_requires_both_expected_edges_and_expires_after_failure(self):
        net = SimpleNamespace(linked=True, width=192, blocks=[None]*3, _board_reads=(0, 1),
                              _index_mode='padding')
        with self.assertRaisesRegex(ValueError, 'three-block'):
            with join_learner.use(net):
                self.fail('Wrong board reads')
        net._board_reads = (0, 2)
        with self.assertRaisesRegex(RuntimeError, 'abort'):
            with join_learner.use(net) as counts:
                pieces = torch.ones(2, 4, 192, requires_grad=True)
                moves = torch.ones(2, 3, 192, requires_grad=True)
                prior = torch.zeros(2, 4, dtype=torch.bool)
                prior[0, 2] = True
                with torch.autocast('cpu', dtype=torch.bfloat16):
                    prev, left, right = net._join_cast(pieces, moves, prior)
                (prev.float().sum()+left.float().sum()+right.float().sum()).backward()
                self.assertTrue(torch.equal(pieces.grad, (2+prior.int())[:, :, None].expand_as(pieces)))
                self.assertTrue((moves.grad == 2).all())
                net._join_cast(pieces, moves, prior)
                self.assertEqual(counts, dict(shared=1, dense=1, board=16, actions=12))
                raise RuntimeError('abort')
        self.assertFalse(hasattr(net, '_join_cast'))

    def test_evidence_rejects_bit_changes_even_with_identical_final_weights(self):
        evidence = dict(weight=join_probe.digest(torch.ones(5)), gradient=join_probe.digest(torch.tensor(0.)),
                        unused=None)
        join_probe.compare(evidence, dict(evidence))
        for replacement in (dict(gradient=join_probe.digest(torch.tensor(-0.))),
                            dict(unused=join_probe.digest(torch.tensor(0.))),
                            dict(adam_step=join_probe.digest(torch.tensor(1)))):
            with self.assertRaises(ValueError):
                join_probe.compare(evidence, evidence | replacement)


if __name__ == '__main__':
    unittest.main()
