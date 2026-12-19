"""E406 coverage and parity across three simultaneous ordered reductions."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import link_reduce
import ordered_plan
import ordered_trial as worker
import resident


class Miniature(torch.nn.Module):
    """Keep the E349 adjoints connected to one differentiable catalogue."""
    linked = True
    _pack_moves = False
    _index_mode = 'padding'

    @staticmethod
    def send(x):
        return x

    receive = local_norm = send

    def _members(self, pieces, board):
        return pieces + link_reduce.ordinary(pieces, board[..., 20:22].long())

    def forward(self, table, board, actions):
        read = getattr(self, '_catalogue_bags', lambda base, ids, fields: base[ids])
        pieces = self._members(read(table, board[..., 0], 32), board)
        menu = read(table, actions[..., 0], 36)
        src, dst = actions[..., 1:3].unbind(-1)
        if hasattr(self, '_menu_pair'):
            source, target = self._menu_pair(pieces, src, dst)
        else:
            padded = torch.nn.functional.pad(pieces, (0, 0, 1, 0))
            source, target = (padded.gather(1, x[..., None].expand_as(menu)) for x in (src, dst))
        return source + menu * target


class OrderedTrial(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        self.menus = worker.trial.menu.menu_reads
        self.net = Miniature()
        gen = torch.Generator().manual_seed(406)
        self.table = torch.randn(9, 48, generator=gen, requires_grad=True)
        self.board = torch.zeros(2, 4, 32, dtype=torch.long)
        self.board[..., 0] = torch.tensor([0, 1, 2, 1])
        self.board[0, :, 20:22] = torch.tensor([[0, 0], [1, 1], [2, 1], [1, 0]])
        self.actions = torch.tensor([[[2, 1, 3], [0, 1, 1], [5, 4, 3]], [[7, 0, 4], [2, 4, 1], [0, 0, 0]]])
        self.grad = torch.randn(2, 3, 48, generator=gen)

    def stage(self):
        dense = np.zeros((9, 32), dtype=np.int16)
        dense[1:] = self.board.reshape(8, 32).numpy()
        info = np.zeros((2, 6), dtype=np.int64)
        info[:, :2] = [[1, 4], [5, 4]]
        resident._check_links(dense, info)

    def evaluate(self):
        y = self.net(self.table, self.board, self.actions)
        return y, torch.autograd.grad(y, self.table, self.grad)[0]

    def restored(self):
        self.assertIs(worker.trial.menu.menu_reads, self.menus)
        self.assertFalse(hasattr(resident, '_check_links'))
        self.assertFalse(hasattr(self.net, '_menu_pair') or hasattr(self.net, '_catalogue_bags'))
        self.assertNotIn('_members', vars(self.net))
        self.assertFalse(self.net._forward_pre_hooks)

    def test_control_untouched_and_two_staged_passes_match_shared_gradients(self):
        worker.child(lambda *_: self.restored(), Path('control/overlap'), 0, True)
        expected = self.evaluate()
        seen = []

        def exercise(*args):
            for _ in range(2):
                self.stage()
                for _ in range(2):
                    with worker.trial.menu.menu_reads(self.net) as counts:
                        for x, y in zip(expected, self.evaluate(), strict=True):
                            self.assertTrue(torch.equal(x, y))
                    self.assertEqual(counts, dict(forward=1, backward=1, actions=6, board=8))
                    seen.append(counts)

        worker.child(exercise, Path('menu/overlap'), 1, True)
        self.assertEqual(len(seen), 4)
        self.restored()

    def test_missing_menu_gradient_or_stage_rejected_and_unwound(self):
        def exercise(*args):
            self.stage()
            with worker.trial.menu.menu_reads(self.net) as counts:
                self.evaluate()
                counts['backward'] -= 1

        with self.assertRaisesRegex(RuntimeError, 'coverage differ'):
            worker.child(exercise, Path('menu/overlap'), 0, True)
        self.restored()
        with self.assertRaisesRegex(RuntimeError, 'Incomplete staged'):
            worker.child(lambda *_: None, Path('menu/overlap'), 0, True)
        self.restored()

    def test_preflight_detects_wrong_gather_and_reader_rejects_cpu_proof(self):
        original = worker.trial.menu.pair
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        with patch.object(worker.trial.menu, 'pair', lambda *args: original(*args)[::-1]):
            with self.assertRaisesRegex(RuntimeError, 'Menu parity'):
                worker.prove('cpu')
        with self.assertRaisesRegex(ValueError, 'device proof'):
            ordered_plan.board_plan.read_trial([dict(worker.PROOF, device='cpu'), {}, {}, {}],
                                                'control-first', 0, None, ordered_plan.ORDERED)


if __name__ == '__main__':
    unittest.main()
