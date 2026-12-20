"""E622. Capture the ordinary compact graph together with seat I/O.

Fixed-policy benchmark only. Keep log-softmax at the real menu width.
Use one synchronous score readback before reusing the shared input area.
"""
from time import perf_counter

import numpy as np
import torch

from actor_compact import HEADER
from inference import RolloutGraphs, bucket
from model import STATE
from native_forward import Forward

ROWS = 384
MAX_WORDS = ROWS * (4 + STATE + 192*32 + 64*36)


class SeatGraphs(RolloutGraphs):
    def __init__(self, net, bank, seats):
        if net.device.type == 'cuda':
            super().__init__(net, True, compact=True)
        else:
            self.net, self.entries, self.oom = net, {}, set()
            self.replays = self.fallback = 0
        self.seats = seats
        self.bank = bank
        self.device_words = torch.empty(MAX_WORDS, dtype=torch.int16, device=net.device)
        self.scratch = np.arange(seats, seats+ROWS, dtype=np.int64)

    def _forward(self, key, *, capture=False):
        rows, board, moves = key
        split = STATE + board*32
        width = split + moves*36
        slots = self.device_words[:4*rows].view(torch.int64)
        data = self.device_words[4*rows:rows*(width+4)].view(rows, width).int()
        hidden = self.bank.index_select(0, slots)
        scores, value, _, after = self.net(data[:, :STATE], data[:, STATE:split].view(rows, board, 32),
                                          data[:, split:].view(rows, moves, 36), hidden)
        self.bank.index_copy_(0, slots, after)
        return scores, value, hidden

    def __call__(self, key, packet):
        if key not in self.entries:
            if self.device_words.is_cuda:
                # Warm-ups execute several times. Give them only synthetic
                # seats so no real history advances before the first replay.
                rows, b, a = key
                warm = torch.zeros_like(packet)
                warm[:4*rows].view(torch.int64).copy_(torch.from_numpy(self.scratch[:rows]))
                warm[4*rows+STATE+b*32+1::STATE+b*32+a*36] = 1
                self.device_words[:len(warm)].copy_(warm)
                self.entries[key] = self._capture(key)
            else:
                self.entries[key] = key, None, None
        _, graph, output = self.entries[key]
        self.device_words[:len(packet)].copy_(packet, non_blocking=True)
        if graph is None:
            return self._forward(key)
        graph.replay()
        self.replays += 1
        return output


class SeatForward(Forward):
    def __init__(self, net, games):
        super().__init__(net, None, games, optimized=True)
        if net.spec.get('profile') != 'manual-compact-9-pass' or net.width != 192 or net.training:
            raise ValueError('Expected frozen compact 9 actor')
        seats = games*2
        bank = self._history.new_zeros(seats+ROWS, self._history.size(1))
        self._history = bank[:seats]
        self.captures = SeatGraphs(net, bank, seats)
        self.packet = torch.empty(MAX_WORDS, dtype=torch.int16, pin_memory=net.device.type == 'cuda')
        self.words = self.packet.numpy()
        self.data = memoryview(self.words).cast('B')

    def pack(self, key, batch, sizes):
        rows, b, a = key
        n = len(batch)
        slots = [2*x['i'] + {'runner': 1, 'corp': 0}[x['side']] for x in batch]
        if len(set(slots)) != n or min(slots) < 0 or max(slots) >= self.games*2:
            raise ValueError('Invalid or duplicate seat')
        split = STATE+b*32
        width = split+a*36
        ends = rows*(width+4)
        index = self.words[:4*rows].view(np.int64)
        index[:n] = slots
        index[n:] = self.captures.scratch[n:rows]
        self.words[4*rows:ends].fill(0)
        self.words[4*rows+n*width+split+1:ends:width] = 1
        pos = 8*rows
        dst = self.data
        for x, (pieces, moves) in zip(batch, sizes, strict=True):
            raw = memoryview(x['row'])
            head, tail = 2*(STATE+pieces*32), 72*moves
            if min(pieces, moves) < 1 or len(raw) != 8+head+tail+2*pieces:
                raise ValueError('Unexpected compact input')
            dst[pos:pos+head] = raw[8:8+head]
            menu = pos + 2*split
            dst[menu:menu+tail] = raw[8+head:8+head+tail]
            pos += width*2
        self.upload_bytes += 2*ends
        return self.packet[:ends]

    @torch.inference_mode()
    def step(self, batch, *, bf16):
        start = perf_counter()
        if self.model.training or (self.model.device.type == 'cuda') != bf16 or not batch:
            raise ValueError('Expected nonempty frozen BF16 CUDA or FP32 CPU frame')
        sizes = [HEADER.unpack_from(x['row'])[:2] for x in batch]
        n = len(batch)
        b, a = map(max, zip(*sizes))
        key = bucket(n, b, a, compact=True)
        if key is None or n > ROWS:
            self.captures.fallback += 1
            return super().step(batch, bf16=bf16)
        self.shape = n, b, a
        packet = self.pack(key, batch, sizes)
        ready = perf_counter()
        self.pack_s += ready - start
        scores, values, hidden = self.captures(key, packet)
        return scores[:n, :a], values[:n], hidden[:n], ready
