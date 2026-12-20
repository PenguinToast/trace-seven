"""E870. Single-pass host preparation for the E851 compact observations.

Only for a primary shadow collector. Preserve the E819 Rust checks, all
active-deal guards, the immutable referee views and the exact packet ABI.
The experiment does not install itself into any training worker.
"""
from struct import Struct

import torch

from compact_packet import HEADER, Hook, require
from stock_upload import Primary


ENTRY = Struct('<8i')
SEATS = ('corp', 'runner')


class OnePass(Primary):
    def requests(self, driver, header, body, n):
        require(driver.shadow and driver.forced_passes and driver.defer_hashes
                and driver.on_frame is None and not driver.keep_frame and driver.registrations is None
                and driver.width == 384 and len(driver.jobs) == 432 and self.pending is None,
                'Expected one primary shadow frame')
        if self.hook is None:
            require(all(j['corp'] == j['runner'] == 'net' for j in driver.jobs), 'Wrong actor')
            self.hook = Hook(self.index, driver, pinned=True)
        hook = self.hook
        require(driver is hook.driver, 'Driver changed during primary')
        # Rust rejects duplicate deals including terminals, bad labels,
        # out-of-range seats, malformed menus and invalid link addresses.
        rows = self.index.rows(header, body)
        pending, deferred, requests = [], [], []
        data = memoryview(body)
        active, started = driver.active, driver.started
        b = a = peak = sends = 0
        for deal, seat, at, board, moves, size, writers, count in ENTRY.iter_unpack(rows):
            if deal == started and deal < len(driver.jobs):
                started += 1
                active.add(deal)
            if deal not in active:
                raise ValueError('Invalid deal or refill order')
            view = data[2*at:2*(at+size)]
            pending.append((deal, moves))
            deferred.append((deal, view))
            requests.append({'i': deal, 'side': SEATS[seat], 'pilot': 'net', 'row': view})
            if board > b:
                b = board
            if moves > a:
                a = moves
            if writers > peak:
                peak = writers
            sends += count
        require(len(requests) == n == len(active), 'Missing live deal')
        driver.started, driver.pending, driver._unhashed = started, pending, deferred

        # The view above uses absolute body offsets. Compact scatter and
        # descriptor carry both require offsets after the terminal prefix.
        skip = HEADER.unpack(header)[3]*16
        if skip:
            rows[:, 2] -= skip//2
        prefix = 4+rows.nbytes
        total = prefix+len(body)-skip
        if hook.host is None or hook.host.numel() < total:
            hook.host = torch.empty(1 << (total-1).bit_length(), dtype=torch.uint8, pin_memory=hook.pinned)
            hook.raw = memoryview(hook.host.numpy())
        hook.raw[:4] = n.to_bytes(4, 'little')
        hook.raw[4:prefix] = memoryview(rows).cast('B')
        hook.raw[prefix:total] = data[skip:]
        hook.packet = hook.host[:total]
        hook.stats = n, b, a, peak, sends
        self.pending = requests
        # The caller can concatenate batches. Keep a separate ordered
        # reference so Primary.consume can reject any changed identity.
        return list(requests)
