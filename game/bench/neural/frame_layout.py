"""CPU prototype for one packed net/net stream with automatic forced passes.

Only the offline replay imports this module. Accept the ordinary shadow
protocol, keep the same deferred hash/send contract as native.Driver and
derive the history address, padding and sampling order during validation.
Mixed policies, compressed frames and TS recovery stay on the normal path.
"""
from dataclasses import dataclass
import sys

import numpy as np
import torch

from model import STATE
from native import COMPACT, END, HEADER, POLICY_LIMIT, POLICY_MAGIC, ROW, SEATS, Driver, manual_features, read


@dataclass(frozen=True, slots=True)
class Layout:
    seats: list
    slots: list
    pieces: list
    board: int
    actions: int

    def retained(self):
        """Make writable, private PPO rows after submission. Never edit the audit bytes."""
        return [np.frombuffer(data, dtype='<i2').copy() for data, _, _ in self.pieces]


class LayoutDriver(Driver):
    def __init__(self, process, jobs, width, *, on_complete=None, **features):
        if (type(width) is not int or not 0 < width <= len(jobs) or not features.get('current_links')
                or features.keys() - manual_features({}).keys()
                or any(job['corp'] != 'net' or job['runner'] != 'net' for job in jobs)):
            raise ValueError('Expected ordinary packed net/net jobs')
        super().__init__(process, jobs, width, forced_passes=True, shadow=True, defer_hashes=True,
                         on_complete=on_complete, **features)
        self.magic = POLICY_MAGIC + (36 if self.linked_choices else 32 if self.structured_runs else 28) + 3
        self.keys = [(i, side) for i in range(len(jobs)) for side in SEATS]

    def receive(self, w):
        if w or self.pending or not self.remaining[0]:
            raise RuntimeError('Out-of-order policy frame')
        source = self.process.stdout
        magic, size, n, done = HEADER.unpack(read(source, HEADER.size))
        if (magic != self.magic or size > 2**29 or done > len(self.active)
                or n != min(self.width, self.remaining[0]-done)):
            raise ValueError('Invalid manual policy header')
        buf = bytes(read(source, size))
        if done * (END.size + 4) > size:
            raise ValueError('Incomplete manual frame')
        results, offset = [], 0
        for _ in range(done):
            deal, side, steps = END.unpack_from(buf, offset)
            offset += END.size
            passes = int.from_bytes(buf[offset:offset+4], 'little')
            offset += 4
            if (deal not in self.active or side > 2 or len(self.trace[deal])+passes != steps
                    or not 0 < steps <= POLICY_LIMIT):
                raise ValueError('Invalid terminal or incomplete episode')
            if side < 2 and self.on_complete is not None:
                self.on_complete(self.jobs[deal]['index'], self.trace[deal])
            self.active.remove(deal)
            self.remaining[0] -= 1
            results.append(dict(i=deal, winner=SEATS[side] if side < 2 else None,
                                steps=steps, forced_passes=passes))

        seen, seats, slots, pieces = set(), [], [], []
        pending, deferred = [], []
        b = a = 0
        for _ in range(n):
            if offset + ROW.size > size:
                raise ValueError('Incomplete manual frame')
            deal, count = ROW.unpack_from(buf, offset)
            offset += ROW.size
            if deal == self.started and self.started < len(self.jobs):
                self.started += 1
                self.active.add(deal)
            # An active deal occurs once. Thus its validated binary seat also
            # selects a unique slot in the original 2*games history table.
            if deal not in self.active or deal in seen:
                raise ValueError('Duplicate or unknown manual seat')
            seen.add(deal)
            data = buf[offset:offset+count*2]
            offset += count*2
            if count < 52 or len(data) != count*2:
                raise ValueError('Invalid compact observation or privileged label')
            board, actions, picked, reward, seat = COMPACT.unpack_from(data)
            if (board < 1 or actions < 1 or seat not in (0, 1)
                    or count != 52 + board*33 + actions*36 or picked != -1 or reward != 0
                    or not data.endswith(b'\xff\xff' * board)):
                raise ValueError('Invalid compact observation or privileged label')
            slot = 2*deal + seat
            slots.append(slot)
            seats.append(self.keys[slot])
            if board > b:
                b = board
            if actions > a:
                a = actions
            # Byte offsets exclude the choice/outcome header and hidden labels.
            pieces.append((data, 2*(52 + board*32), len(data)-2*board))
            pending.append((deal, actions))
            deferred.append((deal, data))
        if seen != self.active or offset != len(buf):
            raise ValueError('Incomplete manual frame')
        self.pending, self._unhashed = pending, deferred
        return dict(batch=Layout(seats, slots, pieces, b, a) if n else None, results=results)


class Stager:
    """Stop at Forward._upload's host boundary. The next stage reuses this buffer."""

    def __init__(self):
        self._host = None

    def stage(self, layout):
        n, b, a = len(layout.slots), layout.board, layout.actions
        split = STATE + b*32
        width = split + a*36
        prefix = 4*n
        total = prefix + n*width
        if not 0 < total <= 2**28 or sys.byteorder != 'little' or STATE != 48:
            raise ValueError('Invalid compact staging size or format')
        if self._host is None or self._host.numel() < total:
            self._host = torch.empty(1 << (total-1).bit_length(), dtype=torch.int16, device='cpu')
            self._array = self._host.numpy()
            self._bytes = memoryview(self._array).cast('B')
        self._array[:prefix].view(np.int64)[:] = layout.slots
        self._array[prefix:total].fill(0)
        at = 2*prefix
        dst = self._bytes
        for data, head, end in layout.pieces:
            src = memoryview(data)
            dst[at:at+head-8] = src[8:head]
            menu = at+2*split
            dst[menu:menu+end-head] = src[head:end]
            at += 2*width
        return self._host[:total], n, b, a
