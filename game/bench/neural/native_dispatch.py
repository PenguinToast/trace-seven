"""Reconstruct native refill batch sizes from complete, ordered decision counts."""
from collections import Counter
import heapq


def dispatch(lengths, slots):
    """Lengths must be available offline. Never reorder jobs by duration."""
    left = list(lengths)
    if not left or min(left) < 1 or slots < 1:
        raise ValueError('Need positive lengths and slots')
    ends = left[:slots]
    heapq.heapify(ends)
    for n in left[slots:]:
        heapq.heapreplace(ends, ends[0] + n)
    events = Counter(ends)
    sizes, current, live = [], 0, len(ends)
    for tick in sorted(events):
        sizes.extend([live] * (tick - current))
        live -= events[tick]
        current = tick
    return sizes
