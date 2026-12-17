"""Record and replay delivery order when training workers advance independently."""
import math


class ReadySchedule:
    def __init__(self, target, delay_ms, replay=None):
        if type(target) is not int or target < 1 or not math.isfinite(delay_ms) or delay_ms < 0:
            raise ValueError('Expected positive worker count and nonnegative wait')
        self.target, self.delay = target, delay_ms * .001
        self.batches = []
        self.replay = replay

    def next(self, sim):
        if self.replay is None:
            group = sim.ready(self.target, self.delay)
        else:
            if len(self.batches) == len(self.replay):
                raise ValueError('Ready schedule ended early')
            group = tuple(self.replay[len(self.batches)])
        if (not group or any(type(w) is not int or w < 0 or w >= len(sim.remaining)
                             or not sim.remaining[w] for w in group) or tuple(sorted(set(group))) != group):
            raise ValueError('Invalid worker dispatch in ready schedule')
        self.batches.append(group)
        return group

    def finish(self):
        if self.replay is not None and len(self.batches) != len(self.replay):
            raise ValueError('Unconsumed worker batches in ready schedule')
