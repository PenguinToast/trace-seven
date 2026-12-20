"""E819. Compare every live and padded tensor on both E726 rotations.

Use the same two local libraries as frame_offsets.py. No weight loading,
network training, sampling or live dispatch. The CPU decoder is the only
producer of these descriptors. Never pass untrusted bytes to this kernel.
"""
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from actor_guard import Guard
from compact_packet import Compact
from actor_speed import links
from dual_report import require
from frame_offsets import capture, Index, SPEC, trial
from frame_scatter import Layout
from inference import bucket
from native import COMPACT
from native_forward import Forward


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
