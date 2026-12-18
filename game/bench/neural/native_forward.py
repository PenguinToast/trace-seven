"""Single-policy inference for validated native driver frames."""
from contextlib import nullcontext
from struct import Struct
from time import perf_counter

import numpy as np
import torch

from model import state_width, STATE, batch_rows


_NO_TRACE = nullcontext()
_COUNTS = Struct('<hh')
_SEAT = {'corp': 0, 'runner': 1}


class Forward:
    """One replay's histories, keyed by original deal and seat, never by lane.

    upload_bytes counts the logical input payload even on CPU. pack_s ends
    after submitting transfers and gathering history. forward_s includes
    waiting for all outstanding work at the single score readback.
    """

    def __init__(self, model, graphs, games, *, optimized=False):
        if games <= 0:
            raise ValueError('Expected a positive game count')
        self.model, self.graphs = model, graphs
        self.games, self.optimized = games, optimized
        self.profile = False
        self.shape = (0, 0, 0)
        self.pack_s = self.forward_s = 0.
        self.upload_bytes = 0
        if optimized:
            self._history = torch.zeros(2 * games, state_width(model), device=model.device)
            self._host = None
        else:
            self._zero = torch.zeros(state_width(model), device=model.device)
            self._memory = {}

    def _pack(self, batch, slots):
        """Upload one contiguous int16 frame and widen only on the device."""
        n = len(batch)
        sizes = [_COUNTS.unpack_from(x['row']) for x in batch]
        b, a = map(max, zip(*sizes))
        dims = self.model.spec['dimensions']
        piece, move = dims['board'], dims['actions']
        split = STATE + b * piece
        width = split + a * move
        # Each int64 history address occupies four int16 words. Keep this
        # prefix aligned, outside the observations seen by the network.
        prefix = 4 * n
        total = prefix + width * n
        device = self.model.device
        if self._host is None or self._host.numel() < total:
            capacity = 1 << (total - 1).bit_length()
            self._host = torch.empty(capacity, dtype=torch.int16, pin_memory=device.type == 'cuda')
            self._array = self._host.numpy()
            self._bytes = memoryview(self._array).cast('B')
        self._array[:prefix].view(np.int64)[:] = slots
        self._array[prefix:total].fill(0)
        # Native rows have a four-word header and a trailing label per
        # piece. Copy only visible fields, with separate board/menu padding.
        dst = self._bytes
        at = 2 * prefix
        for x, (pieces, moves) in zip(batch, sizes):
            src = memoryview(x['row'])
            head = 2 * (STATE + pieces * piece)
            tail = 2 * moves * move
            dst[at:at + head] = src[8:8 + head]
            menu = at + 2 * split
            dst[menu:menu + tail] = src[8 + head:8 + head + tail]
            at += 2 * width
        return self._upload(self._host[:total], n, b, a)

    def _upload(self, host, n, b, a):
        piece, move = self.model.spec['dimensions']['board'], self.model.spec['dimensions']['actions']
        prefix = 4 * n
        split = STATE + b * piece
        width = split + a * move
        self.upload_bytes += host.numel() * 2
        raw = host.to(device=self.model.device, non_blocking=True)
        index = raw[:prefix].view(torch.int64)
        x = raw[prefix:].view(n, width).int()
        inputs = (x[:, :STATE], x[:, STATE:split].view(n, b, piece), x[:, split:].view(n, a, move))
        return inputs, index

    @torch.inference_mode()
    def step(self, batch, *, bf16):
        """Advance one frame and expose logits, values and *pre-action* history.

        The fourth return value is the packing boundary on perf_counter.
        Read scores back before stepping again. The same host staging and
        CUDA graph buffers are reused by the next batch.
        """
        start = perf_counter()
        if not batch:
            raise ValueError('Expected a nonempty native batch')
        with torch.profiler.record_function('queue.pack') if self.profile else _NO_TRACE:
            slots = [2 * x['i'] + _SEAT[x['side']] for x in batch]
            if min(slots) < 0 or max(slots) >= 2 * self.games or len(set(slots)) != len(slots):
                raise ValueError('Invalid or duplicate game seat')
            if self.optimized:
                inputs, index = self._pack(batch, slots)
                hidden = self._history.index_select(0, index)
            else:
                rows = [np.frombuffer(x['row'], dtype='<i2') for x in batch]
                inputs = batch_rows(rows, self.model.device, self.model.spec)
                self.upload_bytes += sum(x.numel() * x.element_size() for x in inputs)
                hidden = torch.stack([self._memory.get(s, self._zero) for s in slots])
            self.shape = len(batch), inputs[1].size(1), inputs[2].size(1)
        ready = perf_counter()
        self.pack_s += ready - start
        with torch.profiler.record_function('queue.submit') if self.profile else _NO_TRACE:
            with torch.autocast(self.model.device.type, dtype=torch.bfloat16, enabled=bf16):
                logits, value, _, after = (self.graphs or self.model)(*inputs, hidden=hidden)
            if self.optimized:
                self._history.index_copy_(0, index, after)
            else:
                self._memory.update(zip(slots, after.unbind(), strict=True))
        return logits, value, hidden, ready

    @torch.inference_mode()
    def run(self, batch):
        logits, value, _, ready = self.step(batch, bf16=self.graphs is not None)
        # The blocking copy also makes the host staging area safe to reuse.
        with torch.profiler.record_function('queue.wait') if self.profile else _NO_TRACE:
            scores = torch.cat((logits.float(), value[:, None]), dim=1).cpu().numpy()
        self.forward_s += perf_counter() - ready
        return scores
