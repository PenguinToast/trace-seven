"""E819. Compare every live and padded tensor on both E726 rotations.

Use the same two local libraries as frame_offsets.py. No weight loading,
network training, sampling or live dispatch. The CPU decoder is the only
producer of these descriptors. Never pass untrusted bytes to this kernel.
"""
from functools import lru_cache
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from actor_guard import Guard
from actor_speed import links
from dual_report import require
from frame_offsets import capture, Index, SPEC, trial
from frame_scatter import Layout
from inference import bucket
from native import COMPACT
from native_forward import Forward


SCATTER = r"""
extern "C" __global__ void compact_frame(const int* info, const float* history,
    int* states, int* boards, int* actions, float* hidden, long long* index,
    int board_cap, int action_cap) {
    int i = blockIdx.y, k = blockIdx.x * blockDim.x + threadIdx.x;
    // E825 keeps one graph and one allocation per bucket across both modes.
    // A descriptor packet starts with a 32-bit count <= 384. In an E769
    // packet word 1 is the positive live count, word 0 is the first slot.
    const short* raw = (const short*)info;
    bool padded = raw[1] != 0;
    int n = padded ? raw[1] : info[0];
    bool live = i < n;
    int base = 0, b = 0, a = 0, slot = 0;
    if (live && padded) {
        b = raw[2]*32;
        a = raw[3]*36;
        base = 4*n + i*(48+b+a);
        slot = raw[4*i];
    } else if (live) {
        const int* entry = info + 1 + 8*i;
        base = 2 + 16*n + entry[2] + 4;
        b = entry[3]*32;
        a = entry[4]*36;
        slot = 2*entry[0] + entry[1];
    }
    if (k == 0) index[i] = slot;
    if (k < 192) hidden[i*192+k] = live ? history[slot*192+k] : 0.0f;
    if (k < 48) states[48*i+k] = live ? raw[base+k] : 0;
    if (k < board_cap) boards[board_cap*i+k] = k < b ? raw[base+48+k] : 0;
    if (k < action_cap)
        actions[action_cap*i+k] = k < a ? raw[base+48+b+k] : (!live && k == 1);
}
"""


@lru_cache(maxsize=1)
def kernel(device):
    with torch.cuda.device(device):
        return torch.cuda._compile_kernel(SCATTER, 'compact_frame')


class Compact:
    def __init__(self, key, history):
        self.key, self.history = key, history
        n, b, a = key
        # Descriptor plus per-row framing, counts, state, board, moves, -1 labels.
        size = 4+n*(32+8+2*(52+33*b+36*a))
        self.packet = torch.empty(size, dtype=torch.uint8, device=history.device)
        device = history.device
        self.static = tuple(torch.empty(*shape, device=device, dtype=torch.int32)
                            for shape in ((n, 48), (n, b, 32), (n, a, 36))) + (
                                torch.empty(n, 192, device=device),)
        self.index = torch.empty(n, dtype=torch.int64, device=device)
        self.launch = kernel(device)

    def scatter(self):
        n, b, a = self.key
        self.launch(grid=((max(192, 32*b, 36*a)+255)//256, n, 1), block=(256, 1, 1),
                    args=[self.packet, self.history, *self.static, self.index, 32*b, 36*a])

    def upload(self, host, n, b, a):
        require((bucket(n, b, a, compact=True) or (n, b, a)) == self.key and host.numel() <= self.packet.numel()
                and host.dtype == torch.uint8 and host.is_contiguous() and host.is_pinned(),
                'Unexpected indexed actor packet')
        self.packet[:host.numel()].copy_(host, non_blocking=True)


class Either(Compact):
    """Same device buffers and capture for both arms of the timing comparison."""
    def upload(self, host, n, b, a):
        if host.dtype == torch.int16:
            require(bucket(n, b, a, compact=True) == self.key and min(b, a) > 0
                    and host.shape == (n*(4+48+b*32+a*36),) and host.is_contiguous()
                    and host.is_pinned(), 'Wrong padded frame')
            host.numpy()[1:4] = n, b, a
            host = host.view(torch.uint8)
        super().upload(host, n, b, a)


class Verify:
    def __init__(self):
        self.history = torch.randn(864, 192, generator=torch.Generator().manual_seed(819)).cuda()
        net = SimpleNamespace(spec=SPEC, width=192, device=torch.device('cuda'))
        self.forward = Forward(net, None, 432, optimized=True)
        self.forward._upload = lambda host, n, b, a: (host, b, a)
        self.layouts = {}
        self.checked = self.fallback = 0

    def __call__(self, d, packet, stats, index):
        n, b, a = stats[:3]
        key = bucket(n, b, a, compact=True)
        if key is None or stats[3] >= links.WIDE:
            self.fallback += n
        if key is None:
            ref, test = None, Compact((n, b, a), self.history)
        else:
            if key not in self.layouts:
                self.layouts[key] = Layout(key, self.history), Either(key, self.history)
            ref, test = self.layouts[key]
        # Original bytes and seat are independent of the copied upload offsets.
        slots = [2*i+COMPACT.unpack_from(row)[4] for i, row in d._unhashed]
        raw, board, moves = self.forward._pack([dict(row=row) for _, row in d._unhashed], slots)
        require((board, moves) == (b, a), 'Changed live shape')
        if ref is None:
            inputs, ids = Forward._upload(self.forward, raw, n, b, a)
            expected = (*inputs, self.history[ids], ids)
        else:
            ref.upload(raw, n, b, a)
            ref.scatter()
            expected = (*ref.static, ref.index)
        test.upload(packet.pin_memory(), n, b, a)
        test.scatter()
        # Wait for both packets before the next frame overwrites their host buffers.
        require(all(torch.equal(x, y) for x, y in zip(expected,
                                                       (*test.static, test.index), strict=True)),
                'Changed visible state, candidate, mask or seat memory')
        if ref is not None:
            test.upload(raw, n, b, a)
            test.scatter()
            require(all(torch.equal(x, y) for x, y in zip(expected, (*test.static, test.index), strict=True)),
                    'Changed E769 padded delivery')
        self.checked += sum(t.numel() for t in expected)


@torch.inference_mode()
def main():
    torch.set_num_threads(1)
    decoder = Index(Path('.neural/frame_offsets.dll'), 432, 384)
    compare = Verify()
    for arm in 'ab':
        before = compare.checked
        compare.fallback = 0
        r = trial(capture(arm), Guard(Path('.neural/guard-e497/actor_guard.dll')), decoder, check=compare)
        print(json.dumps(dict(arm=arm, rows=r['rows'], frames=r['frames'],
                              fallback=compare.fallback, elements=compare.checked-before, routing=r['routing'])), flush=True)


if __name__ == '__main__':
    with device_lock():
        main()
