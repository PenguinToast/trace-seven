"""E661. Inference-only ordered delivery on the local Ada actor without Triton.

From game/ with deterministic cuBLAS and the frame packer set, run
local_delivery.py --check, then use actor_speed.py's options here for a
matched fixed-frame measurement. No trainer, simulator or control edits.
"""
from contextlib import contextmanager
from functools import lru_cache
from hashlib import sha256
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_guard import Guard
import actor_speed
import link_reduce
from stream_fixture import require

GUARD = Path('.neural/guard-e497/actor_guard.dll')
PIN = '2e7c1116db71b6496f472ab58da31c40630ee8221577826c9437c8acda2f5f02'

# No CUDA headers or driver-side allocation. Each warp nominates one
# (sender, channel). Only the first sender to a given receiver writes.
# The ballot enumerates source indices, never float reductions.
BF16 = r"""
typedef unsigned short Scalar;
__device__ float read_scalar(Scalar x) {return __uint_as_float(unsigned(x) << 16);}
__device__ Scalar store_scalar(float x) {
    Scalar out;
    asm("cvt.rn.bf16.f32 %0, %1;" : "=h"(out) : "f"(x));
    return out;
}
"""
FP32 = """
typedef float Scalar;
__device__ float read_scalar(Scalar x) {return x;}
__device__ Scalar store_scalar(float x) {return x;}
"""
DELIVER = r"""
extern "C" __global__ void deliver(const Scalar* x, const int* links, Scalar* out, int slots) {
    const int k = blockIdx.x * 4 + threadIdx.x / 32;
    if (k >= 2 * slots) return;
    const int lane = threadIdx.x % 32;
    const int base = blockIdx.y * slots;
    const int dst = links[2 * (base + k % slots) + k / slots];
    if (dst <= 0 || dst > slots) return;

    float first = 0, extra = 0;
    for (int c = 0; c < 2; ++c) {
        float value = 0, second = 0;
        for (int row = 0; row < slots; row += 32) {
            const int i = row + lane;
            unsigned active = __ballot_sync(0xffffffff, i < slots && links[2*(base+i)+c] == dst);
            while (active) {
                const int sender = row + __ffs(active) - 1;
                if (c * slots + sender < k) return;
                const int a = (base + sender) * 48 + lane;
                value = __fadd_rn(value, read_scalar(x[a]));
                if (lane < 16) second = __fadd_rn(second, read_scalar(x[a+32]));
                active &= active - 1;
            }
        }
        // Match deterministic scatter_add_: reduce the two channels
        // separately in FP32 and round the first before combining.
        if (c == 0) {
            first = read_scalar(store_scalar(value));
            extra = read_scalar(store_scalar(second));
        } else {
            const int p = (base + dst - 1) * 48 + lane;
            out[p] = store_scalar(first + value);
            if (lane < 16) out[p+32] = store_scalar(extra + second);
        }
    }
}
"""


@lru_cache(maxsize=2)
def kernel(device, dtype):
    require(torch.__version__ == '2.9.1+cu130' and torch.cuda.get_device_capability(device) == (8, 9)
            and dtype in (torch.bfloat16, torch.float32), 'Expected local Torch and Ada kernel ABI')
    with torch.cuda.device(device):
        return torch.cuda._compile_kernel(DELIVER, 'deliver', header_code=BF16 if dtype == torch.bfloat16 else FP32)


def deliver(x, links, backward):
    """Called only after the host guard. Wide groups use the original graph."""
    n, b, w = x.shape
    require(not backward and torch.is_inference_mode_enabled() and x.is_cuda
            and torch.are_deterministic_algorithms_enabled() and not torch.is_deterministic_algorithms_warn_only_enabled()
            and 0 < n <= 65535 and 0 < b <= 256 and w == 48 and x.is_contiguous()
            and links.shape == (n, b, 2) and links.device == x.device and links.dtype == torch.int32
            and links.is_contiguous(), 'Invalid ordered actor frame')
    out = torch.zeros_like(x)
    kernel(x.device, x.dtype)(grid=((b+1)//2, n, 1), block=(128, 1, 1), args=[x, links, out, b])
    return out


@contextmanager
def ordered():
    require(sha256(GUARD.read_bytes()).hexdigest() == PIN, 'Changed Rust fan-in guard')
    # OrderedForward captures this operation separately. Never reuse a
    # graph built for the ordinary scatter, or patch PPO backpropagation.
    with patch.object(actor_speed, 'inspect', Guard(GUARD)), patch.object(link_reduce, '_cuda', deliver):
        yield


@torch.inference_mode()
def check():
    torch.use_deterministic_algorithms(True)
    gen = torch.Generator().manual_seed(661)
    count = 0
    for dtype in (torch.bfloat16, torch.float32):
        for b in (1, 15, 31, 32, 33, 64, 96, 128, 160, 192, 224, 255, 256):
            x = torch.randn(11, b, 48, generator=gen).to(device='cuda', dtype=dtype)
            dest = torch.randint(0, b+1, (11, b, 2), dtype=torch.int32, generator=gen)
            dest[:6].zero_()
            k = min(31, b)
            dest[1, :k, 0] = dest[2, :k, 1] = dest[3, :k, :] = 1
            dest[4, :k-1, :] = b
            dest[5, -1, :] = b
            if b >= 4:
                # Verify cancellation, BF16 rounding, self-send and a
                # receiver having both kinds of incoming message.
                dest[5].zero_()
                dest[5, :3, 0] = dest[5, -1, 1] = 1
                x[5, [0, 1, 2, -1], :3] = torch.tensor([[512., 2.**30, 512.], [1., -2.**30, 1.],
                                                       [0., 1., -512.], [-512., -1., 1.]], dtype=dtype, device='cuda')
            require(not link_reduce._wide(dest), 'Test exceeded supported group')
            dest = dest.cuda()
            link_reduce._same(link_reduce.ordinary(x, dest), deliver(x, dest, False), 'local delivery')
            count += x.numel()
    print('exact scalar outputs', count)


if __name__ == '__main__':
    if sys.argv[1:] == ['--check']:
        check()
    else:
        with ordered():
            actor_speed.main()
