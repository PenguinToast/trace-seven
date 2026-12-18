"""E300 source/target gradient equivalence. CUDA is an explicit opt-in."""
from copy import deepcopy
from importlib.util import find_spec
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_pointer as menu
import prefill_bench


def ordinary(pieces, source, target):
    padded = F.pad(pieces, (0, 0, 1, 0))
    return tuple(padded.gather(1, x[..., None].expand(-1, -1, pieces.size(2)))
                 for x in (source, target))


class MenuPointer(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)

    def check_shapes(self, device, interpreter=False):
        gen = torch.Generator().manual_seed(451)
        for slots, moves, width in ((3, 1, 16), (7, 17, 64), (119, 24, 192), (180, 251, 192)):
            with self.subTest(slots=slots, moves=moves):
                x = torch.randn(4, slots, width, generator=gen).to(device).requires_grad_()
                links = torch.randint(slots+1, (4, moves, 2), generator=gen)
                links[0] = 0                         # empty links, nonzero upstream
                links[1, :15, 0] = slots             # last physical address, duplicates
                links[1, :7, 1] = slots              # same destination on both channels
                links[2, :, 0] = 0                   # target-only writers
                links[3, :, 1] = 0                   # source-only writers
                pair = links.to(device).unbind(2)    # noncontiguous addresses
                standard = ordinary(x, *pair)
                grads = torch.randn(2, 4, width, moves, generator=gen).transpose(2, 3).to(device)
                expected, = torch.autograd.grad(standard, x, tuple(grads))
                actual = menu.pair(x, *pair)
                for a, b in zip(actual, standard):
                    self.assertTrue(torch.equal(a, b))
                grad, = torch.autograd.grad(actual, x, tuple(grads))
                self.assertTrue(torch.equal(grad, expected))
                if interpreter:
                    self.assertTrue(torch.equal(menu._ordered_triton(x.shape, *pair, *grads), expected))

    def test_noncontiguous_wide_mixed_and_singleton(self):
        self.check_shapes('cpu')

    @unittest.skipUnless(os.environ.get('TRITON_INTERPRET') == '1' and find_spec('triton'),
                         'requires the optional Triton CPU interpreter')
    def test_interpreter(self):
        self.check_shapes('cpu', interpreter=True)

    @unittest.skipUnless(os.environ.get('TRACE7_TEST_MENU_CUDA') == '1', 'explicit GPU test only')
    def test_cuda(self):
        self.check_shapes('cuda')

    def test_channels_must_sum_separately_before_adding_shared_addresses(self):
        source = torch.tensor([[1, 0]])
        target = torch.tensor([[1, 1]])
        x = torch.ones(1, 1, 1, requires_grad=True)
        gs = torch.tensor([[[1e20], [2.]]])
        gt = torch.tensor([[[-1e20], [1.]]])
        self.assertEqual((gs[0, 0] + gt[0, 0] + gt[0, 1]).item(), 1.)
        for reader in (ordinary, menu.pair):
            dx, = torch.autograd.grad(reader(x, source, target), x, (gs, gt))
            self.assertEqual(dx.item(), 0.)
        only_source = menu.pair(x, source, target)[0]
        self.assertEqual(torch.autograd.grad(only_source.sum(), x)[0].item(), 1.)

    def test_no_cross_observation_addresses_even_if_pad_or_other_channel_valid(self):
        x = torch.ones(2, 3, 9)
        zero = torch.zeros(2, 1, dtype=torch.long)
        for bad in (-1, 4):
            index = torch.tensor([[bad], [0]])
            for ptrs in ((zero, index), (index, zero)):
                with self.assertRaises((IndexError, RuntimeError)):
                    menu.pair(x, *ptrs)
        for args in ((x, zero, zero.int()), (x, zero, zero[:1]), (x.bfloat16(), zero, zero)):
            with self.assertRaises(ValueError):
                menu.pair(*args)

    def test_fp32_and_autocast_optimizers_keep_all_board_paths(self):
        g = torch.Generator().manual_seed(310)
        initial = torch.nn.ModuleList([torch.nn.LayerNorm(32), torch.nn.Linear(32, 32, bias=False),
                                       torch.nn.Linear(32, 32, bias=False)])
        rows = torch.randn(3, 23, 32, generator=g)
        source, target = torch.randint(24, (2, 3, 13), generator=g)
        source[:, :3] = target[:, :3] = 2

        def train(reader, amp):
            layers = deepcopy(initial)
            opt = torch.optim.AdamW(layers.parameters(), lr=3e-6)
            trace = []
            for _ in range(2):
                opt.zero_grad(set_to_none=True)
                with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                    x = layers[0](rows)
                    a, b = reader(x, source, target)
                    # Board gradients arrive via more than just these reads.
                    loss = (layers[1](a) + layers[2](b)).square().mean() + x.sin().mean()
                loss.backward()
                trace.extend(p.grad.clone() for p in layers.parameters())
                torch.nn.utils.clip_grad_norm_(layers.parameters(), 1., error_if_nonfinite=True)
                opt.step()
                trace.extend(p.clone() for p in layers.parameters())
                trace.extend(v.clone() for state in opt.state.values() for v in state.values())
            return trace

        net = SimpleNamespace(linked=True, _index_mode='padding')
        for amp in (False, True):
            with menu.menu_reads(net) as counts:
                candidate = train(net._menu_pair, amp)
            self.assertFalse(hasattr(net, '_menu_pair'))
            self.assertEqual(counts, dict(forward=2, backward=2, actions=78, board=138))
            for a, b in zip(candidate, train(ordinary, amp), strict=True):
                self.assertTrue(torch.equal(a, b))
        with self.assertRaises(KeyboardInterrupt), menu.menu_reads(net):
            raise KeyboardInterrupt
        self.assertFalse(hasattr(net, '_menu_pair'))

    def test_missing_or_incomplete_evidence_rejected(self):
        step = [{'menu_reads': dict(forward=2, backward=2, actions=72, board=108)},
                {'ppo_prefill': False}, {'ppo': {'padding': {key: {'allocated': n}
                    for key, n in dict(board=108, actions=72, steps=24).items()}}}]
        with patch.object(prefill_bench, 'evidence', return_value={}) as baseline:
            report = menu.evidence(step * 2, 'menu', 1, False)
            self.assertEqual(len(report['menu_reads']), 2)
            baseline.assert_called_once_with(step[1:] * 2, 'no-prefill', 1, False)
            for key, value in (('actions', 73), ('board', 107), ('backward', 1), ('forward', True)):
                partial = deepcopy(step)
                partial[0]['menu_reads'][key] = value
                with self.assertRaises(ValueError):
                    menu.evidence(step + partial, 'menu', 1, False)
            for mode, rows in [('menu', step), ('menu', step[1:] + step + step[:1]), ('no-prefill', step*2)]:
                with self.assertRaises(ValueError):
                    menu.evidence(rows, mode, 1, False)
        with self.assertRaises(ValueError):
            menu.inject(b'other model')
