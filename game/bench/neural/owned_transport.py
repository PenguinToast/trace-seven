"""E965. Assign each primary frame one owner from pipe receipt to training.

The fast path is for a single indexed, deferred-hash actor. It requires
E900's pinned driver and E849's decoder. Never reuse a received allocation
on the next read. No ownership transfer until the policy has consumed the
batch and the independent observation hashes have drained.
"""
import ctypes as ct

import numpy as np

from compact_packet import HEADER, require


def adapt(raw):
    """One transport substitution after the E900 source has been authenticated."""
    old = b'        buf = bytes(read(source, size))'
    new = (b'        buf = (self.transport.receive(source, size, n, done) if n and hasattr(self, "transport")\n'
           b'               else bytes(read(source, size)))')
    require(raw.count(old) == 1, 'Changed native reader')
    return raw.replace(old, new)


class Transfer:
    def __init__(self, driver, actor):
        require(driver.shadow and driver.forced_passes and driver.defer_hashes and driver.on_frame is None
                and not driver.keep_frame and driver.registrations is None and not driver.started
                and not hasattr(driver, 'transport') and driver.width == 384 and len(driver.jobs) == 432
                and all(j['corp'] == j['runner'] == 'net' for j in driver.jobs)
                and actor.hook is None and actor.pending is None, 'Expected an unused indexed primary')
        self.driver, self.actor, self.original = driver, actor, actor.index
        self.buf = self.original.buf
        self.block = None
        self.decoded = False
        self.count = self.total = 0
        driver.transport = actor.index = self

    def receive(self, source, size, n, done):
        require(self.block is None and not self.decoded and 0 < n <= len(self.buf) and 0 <= done <= 384
                and 16*done < size <= 2**29 and size%2 == 0 and not self.driver._unhashed,
                'Overlapping or malformed primary read')
        block = np.empty(size//2, dtype='<i2')
        if source.readinto(memoryview(block).cast('B')) != size:
            raise EOFError('Short direct body')
        self.n, self.skip = n, 16*done
        # Decoder, fallback, deferred hashes and packet preparation borrow
        # the same read-only array. The mutable device upload buffer is separate.
        block.flags.writeable = False
        self.block = block
        return memoryview(block).cast('B')

    def rows(self, header, body):
        _, size, n, done = HEADER.unpack(header)
        block = self.block
        require(block is not None and not self.decoded and isinstance(body, memoryview)
                and body.readonly and body.obj is block and body.c_contiguous and len(body) == size == block.nbytes
                and body.format == 'B' and n == self.n and done*16 == self.skip, 'Mismatched indexed body')
        # The pinned synchronous decoder validates every range and hidden
        # target sentinel. Keep both owner and view live across this call.
        require(self.original.decode(ct.c_char_p(block.ctypes.data), size, n, done, self.original.games,
                                     self.buf.ctypes.data, len(self.buf)) == n, 'Invalid compact frame')
        self.decoded = True
        return self.buf[:n]

    def retain(self, storage):
        block = self.block
        require(self.decoded and block is not None and not block.flags.writeable
                and self.actor.pending is None and not self.driver._unhashed
                and len(self.driver.pending) == self.n, 'Borrowed frame still in use')
        # Hook.stage removed terminal bytes from the upload only. Restore
        # their offset in the private table. E964 accepts these full blocks.
        meta = self.buf[:self.n, :6].copy()
        meta[:, 2] += self.skip//2
        starts = meta[:, 2]
        ends = starts.astype(np.int64)+meta[:, 5]
        require(starts[0] == self.skip//2+4 and ends[-1] == len(block) and (meta[:, 5] >= 52).all()
                and np.array_equal(starts[1:], ends[:-1]+4), 'Inconsistent owned frame')
        meta.flags.writeable = False
        block.flags.writeable = True
        rows = [block[p:q] for p, q in zip(starts.tolist(), ends.tolist(), strict=True)]
        storage.frames.append((block, meta, rows))
        self.count += 1
        self.total += self.n
        self.block, self.decoded = None, False
        return rows

    def close(self):
        require(self.block is None and not self.decoded and self.driver.transport is self
                and self.actor.index is self and not self.driver.remaining[0] and self.actor.pending is None
                and self.total == self.actor.rows > 0 and self.count == self.actor.frames, 'Incomplete transport')
        self.actor.index = self.original
        del self.driver.transport
