"""E629. Capture a whole grouped PPO minibatch from its 64 GPU history IDs.

One graph lives for at most two passes through the same immutable trajectory
tables. Optimizer, clipping, norm checks and submission order stay outside.
"""
from functools import partial
from time import perf_counter
from unittest.mock import patch

import torch

import encoder_pack
from ppo_graph import Replay, compute
from stream_fixture import require


# (pieces, options, directed links, dense legal menu) per recurrent group.
# Sizes fit from A1. Test these unchanged on B1. Never truncate a long tail.
CAPACITIES = ((144, 48, 160, 16), (192, 64, 320, 16), (208, 96, 320, 24))


def capacity(rows, shape):
    if rows == 64:
        for bounds in CAPACITIES:
            if all(a <= b for a, b in zip(shape, bounds, strict=True)):
                return bounds
    return None


class Batch:
    """Load all dense loss inputs and compact board inputs from the same IDs."""
    def __init__(self, layout, ids, shape):
        self.layout, self.ids, self.shape = layout, ids, shape
        self.cache = layout.cache

    def gather(self, blocks, length, beliefs):
        require(not beliefs and length == 16 and len(blocks) == len(self.ids), 'Unexpected learner inputs')
        # The encoder reads every board feature from its own ragged table.
        # Only the batch dimension of the old board tensor is inspected.
        return self.cache._gather(self.ids, 1, self.shape[3], False)

    def readout_layout(self, blocks, width):
        require(width == self.shape[3], 'Truncated menu')
        return None

    def forward(self, net, *args, **kwargs):
        data = self.layout.select(self.ids, self.shape[3], self.shape[:3])
        return encoder_pack.forward(net, data, *args, **kwargs)


class Plan:
    def __init__(self, layout, args, capture):
        self.layout, self.args, self.capture = layout, args, capture
        # The pair is a constant of every graph in this plan. The seat
        # selecting a share is a live input and can change on each replay.
        pair = getattr(args, 'seat_critic', (1., 1.))
        require(isinstance(pair, (tuple, list)) and len(pair) == 2
                and all(type(x) in (float, int) and 0 <= x <= 1 for x in pair),
                'Expected Corp and Runner critic shares between zero and one')
        self.seat_critic = tuple(pair)
        self.bounded_hedge = getattr(args, 'bounded_hedge', False)
        self.reference_kl = getattr(args, 'reference_kl', False)
        require(self.reference_kl is hasattr(layout.cache, 'reference_logp'), 'Missing or unexpected reference table')
        self.self_clone = getattr(args, 'self_clone', None)
        require(self.self_clone in (None, 'positive', 'uniform'), 'Unknown self-cloning objective')
        self.graphs = {}
        self.packed = self.legal_slots = self.hits = self.tail = 0
        self.setup_s = 0.
        device = layout.cache.device
        require(not capture or device.type == 'cuda', 'CUDA required for replay')
        # Small rehearsals can have fewer total source slots than the
        # padded capacities. A larger address vector exposes only zero pads.
        layout.columns = torch.arange(max(len(layout.columns), max(max(s) for s in CAPACITIES)), device=device)


    def update(self, net, opt, blocks, length, rl, amp, bonus, kl, **kwargs):
        require(tuple(getattr(self.args, 'seat_critic', (1., 1.))) == self.seat_critic,
                'Changed seat critic shares within a PPO plan')
        require(getattr(self.args, 'bounded_hedge', False) is self.bounded_hedge,
                'Changed actor gradient within a PPO plan')
        require(getattr(self.args, 'reference_kl', False) is self.reference_kl,
                'Changed reference KL within a PPO plan')
        require(getattr(self.args, 'self_clone', None) == self.self_clone,
                'Changed self-cloning within a PPO plan')
        schedule = kwargs['resident']
        pos = schedule.next
        require(schedule.chunks[pos] is blocks and schedule.cache is self.layout.cache and rl
                and kwargs['backward_only'] and not kwargs['beliefs'] and length == self.args.length == 16
                and amp == self.args.bf16 and bonus == self.args.entropy and kl == self.args.kl_penalty
                and not kwargs['detached'] and not kwargs['runner_barrier'] and kwargs['hazard'] is None
                and kwargs['mechanics_weight'] == .2 and kwargs['critic_share'] == 1.
                and kwargs['memory_credit'] is None, 'Unexpected PPO batch or objective')
        ids = schedule.ids[pos]
        b, a = schedule.shapes[pos]
        schedule.next += 1
        host_ids = [schedule.cache.index[id(s), start] for s, start in blocks]
        shape = (*map(int, self.layout.widths[host_ids].max(0)), a)
        key = capacity(len(blocks), shape)
        if key and key[3] > len(self.layout.cache.apos):
            key = None
        # Keep the original coverage counters for checking both shuffles.
        # Count actual projections and padded action readout separately.
        stats = kwargs['slots']
        n = length*len(blocks)
        stats['steps'] += n
        stats['board'] += n*b
        stats['actions'] += n*a
        widths = key or shape
        self.packed += len(blocks)*sum(widths[:2])
        self.legal_slots += n*widths[3]
        if key:
            self.hits += 1
        else:
            self.tail += 1
        indices = kwargs['change_indices']
        if self.capture and key:
            if key not in self.graphs:
                start = perf_counter()
                batch = Batch(self.layout, ids.clone(), key)
                with patch.object(net, 'forward', partial(batch.forward, net, seat_critic=self.seat_critic)):
                    self.graphs[key] = Replay(net, opt, batch, blocks, self.args, indices)
                self.setup_s += perf_counter()-start
            graph = self.graphs[key]
            graph.data.ids.copy_(ids)
            return graph.run()
        batch = Batch(self.layout, ids, widths)
        with patch.object(net, 'forward', partial(batch.forward, net, seat_critic=self.seat_critic)):
            return compute(net, opt, batch, blocks, self.args, indices)

    def report(self):
        return dict(eligible=self.hits, dynamic=self.tail, captures=len(self.graphs),
                    capture_host_s=self.setup_s, readout=self.legal_slots)
