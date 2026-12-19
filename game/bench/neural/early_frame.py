"""Launch inference from the immutable, checked Rust frame before Python decoding.

One primary, one batch in flight. Only the ordinary driver can commit a
transition, sample, or submit to the TS referee. A decoding error aborts the
whole provisional batch, including its private device history.
"""
from time import perf_counter

import torch

from frame_stage import FramePacker
from native import HEADER, ROW, SEATS
from native_forward import Forward


class EarlyFrame(Forward):
    def __init__(self, model, graphs, games, library, bf16):
        super().__init__(model, graphs, games, optimized=True)
        profile = model.spec['profile']
        self.packer = FramePacker(library, games, len(model.spec['cardIds']), profile=profile,
                                  shadow=True, pin_memory=model.device.type == 'cuda')
        self.terminal = 16 if profile.endswith('-pass') else 12
        self.bf16 = bf16
        self.pending = None
        self.frames = 0
        self.submit_s = 0.

    @torch.inference_mode()
    def start(self, header, body):
        """Rust checks labels, shapes, bounds and history indices before upload."""
        if self.pending is not None:
            raise ValueError('Outstanding shadow inference')
        start = perf_counter()
        raw = self.packer.stage(header, body)
        self.shape = self.packer.shape
        inputs, index = self._upload(raw, *self.shape)
        hidden = self._history.index_select(0, index)
        ready = perf_counter()
        self.pack_s += ready - start
        with torch.autocast(self.model.device.type, dtype=torch.bfloat16, enabled=self.bf16):
            logits, values, _, after = (self.graphs or self.model)(*inputs, hidden=hidden)
        self._history.index_copy_(0, index, after)
        self.pending = body, self.terminal * HEADER.unpack(header)[3], (logits, values, hidden)
        self.frames += 1
        self.submit_s += perf_counter() - start

    def step(self, batch, *, bf16):
        """The driver must have accepted exactly these rows, in this order."""
        if self.pending is None or self.bf16 != bf16 or len(batch) != self.shape[0]:
            raise ValueError('Missing or mismatched early frame')
        body, offset, result = self.pending
        for item in batch:
            deal, words = ROW.unpack_from(body, offset)
            offset += ROW.size
            data = item['row']
            if (deal != item['i'] or item['side'] != SEATS[body[offset+8]] or item['pilot'] != 'net'
                    or type(data) is not bytes or len(data) != words*2 or not body.startswith(data, offset)):
                raise ValueError('Decoded policy observation changed during inference')
            offset += words*2
        if offset != len(body):
            raise ValueError('Incomplete early frame')
        # The arena performs its normal blocking behavior readback before
        # the next receive. No host or graph storage is reused until then.
        self.pending = None
        return *result, perf_counter()
