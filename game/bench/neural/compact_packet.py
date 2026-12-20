"""Compact primary actor uploads for the local and sealed training workers.

Only the trusted Rust decoder may produce descriptors. Keep this module
independent of the simulator entry point (also executed via runpy).
"""
import ctypes as c
from functools import lru_cache
from struct import Struct
from time import perf_counter

import numpy as np
import torch

from inference import bucket


HEADER = Struct('<4I')


def require(ok, message):
    if not ok:
        raise ValueError(message)


class Index:
    """One synchronous decoder. Output is borrowed until the next call."""
    def __init__(self, library, games, width):
        require(0 < width <= games <= 16384, 'Invalid recurrent address range')
        self.games = games
        self.buf = np.empty((width, 8), dtype=np.int32)
        self.decode = c.CDLL(str(library.resolve(strict=True))).frame_offsets_v1
        self.decode.argtypes = [c.c_char_p, c.c_size_t, c.c_uint32, c.c_uint32,
                                c.c_uint32, c.c_void_p, c.c_uint32]
        self.decode.restype = c.c_int32

    def rows(self, header, body):
        _, size, n, done = HEADER.unpack(header)
        require(type(body) is bytes and size == len(body) and n <= len(self.buf)
                and self.decode(body, size, n, done, self.games, self.buf.ctypes.data,
                                len(self.buf)) == n, 'Invalid compact frame')
        return self.buf[:n]


def accept(driver, entries, body):
    """After Driver's header, retirements and callbacks. Keep exact audit bytes."""
    data = memoryview(body)
    pending, deferred = [], []
    for deal, _, at, _, moves, size, _, _ in entries.tolist():
        if deal == driver.started and deal < len(driver.jobs):
            driver.started += 1
            driver.active.add(deal)
        if deal not in driver.active:
            raise ValueError('Invalid deal or refill order')
        pending.append((deal, moves))
        deferred.append((deal, data[2*at:2*(at+size)]))
    # Unique deals are mandatory in the decoder, including retired deals.
    require(len(pending) == len(driver.active), 'Missing live deal')
    driver.pending, driver._unhashed = pending, deferred


class Indexed(Exception):
    """Stop before the reference parses a second time. Offline timing only."""


class Hook:
    def __init__(self, index, driver, *, pinned=False):
        self.index, self.driver, self.pinned = index, driver, pinned
        self.host = None

    def __call__(self, header, body):
        self.tick = perf_counter()
        if self.index is None:
            return
        self.stage(header, body)
        raise Indexed

    def stage(self, header, body):
        rows = self.index.rows(header, body)
        accept(self.driver, rows, body)
        # Prefix is one int32 live count and eight int32s per row.
        # Drop terminals from the upload. Adjust offsets by the same amount.
        skip = HEADER.unpack(header)[3]*16
        rows[:, 2] -= skip//2
        n = len(rows)
        prefix = 4+rows.nbytes
        total = prefix+len(body)-skip
        if self.host is None or self.host.numel() < total:
            self.host = torch.empty(1 << (total-1).bit_length(), dtype=torch.uint8, pin_memory=self.pinned)
            self.raw = memoryview(self.host.numpy())
        self.raw[:4] = n.to_bytes(4, 'little')
        self.raw[4:prefix] = memoryview(rows).cast('B')
        self.raw[prefix:total] = memoryview(body)[skip:]
        self.packet = self.host[:total]
        b, a, peak = rows[:, [3, 4, 6]].max(axis=0).tolist()
        self.stats = (n, b, a, peak, int(rows[:, 7].sum()))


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
    def __init__(self, key, history, *, static=None):
        self.key, self.history = key, history
        n, b, a = key
        # Descriptor plus per-row framing, counts, state, board, moves, -1 labels.
        size = 4+n*(32+8+2*(52+33*b+36*a))
        self.packet = torch.empty(size, dtype=torch.uint8, device=history.device)
        device = history.device
        shapes = ((n, 48), (n, b, 32), (n, a, 36), (n, 192))
        types = (torch.int32, torch.int32, torch.int32, torch.float32)
        if static is None:
            static = tuple(torch.empty(*s, device=device, dtype=t) for s, t in zip(shapes, types, strict=True))
        # An existing capture owns its input addresses. Reject incompatible
        # layouts before any raw device pointer reaches the kernel.
        require(len(static) == 4 and all(v.shape == s and v.dtype == t and v.is_contiguous()
                and v.device == device for v, s, t in zip(static, shapes, types, strict=True))
                and history.ndim == 2 and history.shape[1] == 192 and history.is_contiguous()
                and history.dtype == torch.float32 and history.is_cuda, 'Invalid graph buffers')
        self.static = static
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
