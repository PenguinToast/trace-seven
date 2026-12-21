"""E1131. Retain the three grouped PPO captures in one benchmark learner.

Run in a dedicated process on the original worker modules. Each update
gets a fresh planner, schedule and eager path. The graph pool owns only
its slots, CUDA graph objects and constants. No deployment or checkpoint.
"""
from collections import Counter
from contextlib import contextmanager
from functools import partial
from time import perf_counter
from unittest.mock import patch

import torch

import encoder_graph as encoder
from ppo_slots import BOUNDS, Slots
from stream_fixture import require


def tensor(t):
    if t is None:
        return None
    return id(t), t.data_ptr(), t.size(), t.stride(), t.dtype, t.device, t.requires_grad


def policy(model, opt, cfg):
    """Addresses stay fixed, trainable parameter *contents* change after every batch."""
    parameters = tuple(model.parameters())
    require(tuple(id(p) for group in opt.param_groups for p in group['params']) ==
            tuple(map(id, parameters)), 'Different optimizer order')
    require(model.training and model._index_mode == 'padding' and not model._pack_moves
            and model.linked and model.spec['profile'] == 'manual-compact-9-pass'
            and model.config == dict(width=192, depth=3, mechanics=True)
            and cfg.length == 16 and cfg.batch == 1024
            and cfg.entropy == .003 and cfg.kl_penalty == .2 and cfg.queued_ppo and cfg.bucket
            and getattr(cfg, 'mechanics_weight', .2) == .2
            and tuple(getattr(cfg, 'seat_critic', (1., 1.))) == (1., 1.)
            and not any(getattr(cfg, k, None) for k in
                        ('self_clone', 'bounded_hedge', 'reference_kl', 'critic_loss', 'memory_credit',
                         'beliefs', 'runner_barrier', 'pair_gradients')), 'Changed replay objective')
    stream = torch.cuda.current_stream(model.device).cuda_stream if model.device.type == 'cuda' else None
    return (id(model), id(opt), tuple((k, id(v), v.training) for k, v in model.named_modules()),
            tuple(map(tensor, parameters)), tuple(map(tensor, model.buffers())), model.catalog_hash,
            cfg.bf16, cfg.entropy, cfg.kl_penalty, stream, torch.get_float32_matmul_precision(),
            torch.are_deterministic_algorithms_enabled(), torch.is_deterministic_algorithms_warn_only_enabled())


def buffers(slots):
    c = slots.cache
    return tuple(map(tensor, [*slots.storage.values(), *slots.tables, slots.prior, slots.back,
                              slots.starts, slots.width, slots.columns, slots.bits, c.bpos, c.apos,
                              c.targets, c.hidden, c.board, c.actions, c.states, c.info, c.rows, c.valid]))


def binding(graph):
    return (id(graph), id(graph.data.layout), id(graph.data.cache), graph.data.shape,
            tensor(graph.data.ids), tensor(graph.indices), tuple(map(tensor, graph.grads)),
            tuple(map(id, graph.params)), tensor(graph.metrics))


class Calls(dict):
    """Count submitted graph calls separately from captures or warmup."""

    def __init__(self, prior):
        super().__init__(prior)
        self.calls = Counter()
        self.prior = set(prior)

    def __getitem__(self, key):
        graph = super().__getitem__(key)
        self.calls[key] += 1
        return graph

    def receipt(self, plan, overflow):
        keys = set(self.calls)
        new = keys-self.prior
        require(set(self) == self.prior | new and keys <= set(encoder.CAPACITIES)
                and sum(self.calls.values()) == plan.hits and bool(new) == (plan.setup_s > 0),
                'Unaccounted PPO capture or replay')
        return dict(used=sorted(keys), new=sorted(new), reused=sorted(keys & self.prior),
                    calls=sum(self.calls.values()), dynamic=plan.tail,
                    capture_s=plan.setup_s, overflow=overflow)


class Bank:
    def __init__(self, model, opt, cfg, bounds=BOUNDS):
        self.signature = policy(model, opt, cfg)
        self.slots = Slots(model.device, bounds)
        self.sources = buffers(self.slots)
        self.graphs, self.fixed = {}, {}
        self.busy = self.failed = False

    def guard(self, model, opt, cfg):
        require(self.signature == policy(model, opt, cfg), 'Changed learner or optimizer')
        require(self.sources == buffers(self.slots), 'Replaced source storage')
        require(self.fixed == {k: binding(v) for k, v in self.graphs.items()}, 'Replaced replay storage')

    @contextmanager
    def bind(self, plan, model, opt):
        """The caller must finish its two passes before releasing this scope."""
        require(not self.busy and not self.failed and plan.capture and not plan.graphs
                and not (plan.hits or plan.tail), 'Expected a fresh plan and healthy bank')
        self.busy = True
        try:
            self.guard(model, opt, plan.args)
            start = perf_counter()
            fits = self.slots.fill(plan.layout)
            self.fill_host_s = perf_counter()-start
            calls = plan.graphs = Calls(self.graphs if fits else {})
            original = encoder.Replay

            def capture(net, optimizer, batch, blocks, args, indices):
                require(net is model and optimizer is opt and batch.layout is plan.layout
                        and batch.shape in encoder.CAPACITIES and len(batch.ids) == 64,
                        'Changed capture context')
                if not fits:
                    return original(net, optimizer, batch, blocks, args, indices)
                # Plan.update has already rebound forward to the fresh
                # batch. Replace BOTH gather and forward during capture.
                fixed = encoder.Batch(self.slots, batch.ids, batch.shape)
                with patch.object(net, 'forward', partial(fixed.forward, net)):
                    graph = original(net, optimizer, fixed, blocks, args, indices)
                self.fixed[batch.shape] = binding(graph)
                return graph

            with patch.object(encoder, 'Replay', capture):
                yield
            self.last = calls.receipt(plan, not fits)
            if fits:
                self.graphs = dict(calls)
            self.guard(model, opt, plan.args)
        except BaseException:
            self.failed = True
            raise
        finally:
            self.busy = False
