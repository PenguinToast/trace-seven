"""E354 exact PPO board adjoint checks.

Run as a CPU unittest (optionally set TRITON_INTERPRET=1 before startup).
Only the explicit script argument --cuda runs the wider device proof.
"""
import os
from pathlib import Path
import sys
import unittest

if __name__ == '__main__' and sys.argv[1:] == ['--cuda']:
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')

import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
import board_adjoint
import board_device


def ordinary(x, source, target, prior):
    """Original graph order. Both menu channels share one padded board."""
    padded = F.pad(x, (0, 0, 1, 0))

    def read(index):
        return padded.gather(1, index[..., None].expand(-1, -1, x.size(2)))

    return read(source), read(target), prior[:, None].float() @ x, x


def _paths(reader, x, links, prior, amp):
    with torch.autocast(x.device.type, dtype=torch.bfloat16, enabled=amp):
        source, target, previous, live = reader(x, *links.unbind(2), prior)
        # The attention backward supplies a strided slice into a larger
        # buffer. Other gradients still own the rest of this storage.
        attention = torch.cat((live, torch.zeros_like(source)), 1)
        return source, target, previous, attention


def _check(device, slots, moves, width, amp):
    gen = torch.Generator().manual_seed(354)
    n = 6
    x = torch.randn(n, slots, width, generator=gen).to(device).requires_grad_()
    links = torch.randint(slots + 1, (n, moves, 2), generator=gen)
    links[:2] = 0  # null board gradients, then a prior-only writer
    links[2, :, 0] = 0
    links[3, :, 1] = 0
    links[2, 0, 1] = links[3, 0, 0] = 1
    links[4] = slots  # shared last slot, both channels, every column
    links[5, ::3] = 1
    links = links.to(device)
    prior = torch.zeros(n, slots, 2, dtype=torch.bool)
    prior[1, -1, 0] = prior[2, 0, 0] = prior[4, -1, 0] = True
    prior = prior.to(device)[..., 0]
    ref = _paths(ordinary, x, links, prior, amp)
    grads = [torch.randn(n, width, value.size(1), generator=gen)
             .to(device=device, dtype=value.dtype).transpose(1, 2) for value in ref]
    # Keep features contiguous here, as in a gradient of attention output.
    grads[-1] = grads[-1].contiguous()
    before = [v.clone() for v in grads]
    expected, = torch.autograd.grad(ref, x, grads)
    readers = [board_device.joint]
    if device == 'cpu':
        readers.append(board_adjoint.joint)
    for reader in readers:
        actual = _paths(reader, x, links, prior, amp)
        for a, b in zip(actual, ref, strict=True):
            torch.testing.assert_close(a, b, rtol=0, atol=0)
        grad, = torch.autograd.grad(actual, x, grads)
        torch.testing.assert_close(grad, expected, rtol=0, atol=0)
        for a, b in zip(grads, before, strict=True):
            torch.testing.assert_close(a, b, rtol=0, atol=0)


def _order(device, amp):
    # FP32 addition loses units next to 2**32. The three features detect
    # combined channel reduction, prior added last and reordering within a
    # channel respectively. All inputs are exactly representable in BF16.
    big = 2.**32
    x = torch.ones(1, 1, 3, device=device, requires_grad=True)
    links = torch.ones(1, 3, 2, dtype=torch.long, device=device)
    prior = torch.ones(1, 1, dtype=torch.bool, device=device)
    for reader in (ordinary, board_device.joint):
        paths = _paths(reader, x, links, prior, amp)
        dense = torch.zeros_like(paths[-1])
        dense[0, 0] = x.new_tensor([1., big, 0.])
        gradients = (x.new_tensor([[[big, 2., big], [1., 0., -big], [0., 0., 1.]]]),
                     x.new_tensor([[[-big, 0., 0.], [1., 0., 0.], [0., 0., 0.]]]),
                     paths[2].new_tensor([[[0., -big, 0.]]]), dense)
        dx, = torch.autograd.grad(paths, x, gradients)
        torch.testing.assert_close(dx, x.new_tensor([[[1., 2., 1.]]]), rtol=0, atol=0)


class BoardDevice(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)

    def test_shared_prior_duplicate_scattered_and_missing_pointers(self):
        for amp in (False, True):
            for shape in ((3, 1, 8), (7, 5, 13), (9, 31, 16), (9, 32, 16)):
                with self.subTest(shape=shape, amp=amp):
                    _check('cpu', *shape, amp)

    def test_accumulation_order(self):
        for amp in (False, True):
            _order('cpu', amp)

    def test_reject_cross_observation_and_ambiguous_prior(self):
        x = torch.ones(2, 3, 4)
        zero = torch.zeros(2, 1, dtype=torch.long)
        prior = torch.zeros(2, 3, dtype=torch.bool)
        for n in (-1, 4):
            bad = torch.tensor([[n], [0]])
            for links in ((bad, zero), (zero, bad)):
                with self.assertRaises((IndexError, RuntimeError)):
                    board_device.joint(x, *links, prior)
        prior[0, :2] = True
        with self.assertRaises((IndexError, RuntimeError)):
            board_device.joint(x, zero, zero, prior)

    def test_reject_unsupported_dtypes_and_shapes(self):
        x = torch.ones(2, 3, 4)
        links = torch.zeros(2, 1, dtype=torch.long)
        prior = torch.zeros(2, 3, dtype=torch.bool)
        for args in ((x.bfloat16(), links, links, prior), (x, links.int(), links, prior),
                     (x, links, links[:1], prior), (x, links, links, prior.int()),
                     (x, links, links, prior[:, :2])):
            with self.assertRaises(ValueError):
                board_device.joint(*args)


def prove_cuda():
    """Explicit device run with the real CUDA launcher and deterministic gather."""
    if os.environ.get('TRITON_INTERPRET') == '1':
        raise RuntimeError('CUDA proof requires the compiled kernel')
    torch.use_deterministic_algorithms(True)
    for amp in (False, True):
        _order('cuda', amp)
        for shape in ((3, 1, 16), (9, 7, 32), (119, 24, 192), (153, 31, 192), (153, 32, 192),
                      (153, 49, 192), (180, 251, 192), (197, 516, 192)):
            _check('cuda', *shape, amp)
            print('exact', shape, 'bf16' if amp else 'fp32', flush=True)


if __name__ == '__main__':
    if sys.argv[1:] == ['--cuda']:
        prove_cuda()
    else:
        unittest.main()
