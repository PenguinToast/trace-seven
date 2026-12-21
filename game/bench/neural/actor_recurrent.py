"""E1114. Replay both seats from zero history over one frozen E1100 dispatch.

Usage on an idle device alongside the sealed learner and original arena:
actor_recurrent.py DIRECTORY JOB EXE WEIGHT LIBRARY. The simulation always
receives the recorded choices. Changed scores are evidence about this fixed
history only. They never determine the next observation or a PPO target.
"""
import argparse
import ast
from collections import Counter
import json
import os
from pathlib import Path
import random
import struct
import sys
from types import SimpleNamespace

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_dispatch as dispatch
from actor_receive import drift, graph, incoming
from compact_packet import Compact, Hook, HEADER
from dual_report import digest, require
from inference import RolloutGraphs, bucket


def sampler(source):
    """Check and use exactly the original 24-bit draws and FP32 accumulation."""
    parts = [ast.get_source_segment(source, node) for node in ast.parse(source).body
             if isinstance(node, ast.FunctionDef) and node.name in ('_draws', '_sample')]
    raw = ('\n'.join(parts)+'\n').encode()
    require(digest(raw) == drift.SAMPLER, 'Different policy sampler')
    namespace = {'np': np}
    exec(compile(raw, '<E1100 sampler>', 'exec'), namespace)
    return namespace['_draws'], namespace['_sample']


class PairedChoices:
    def __init__(self, seed, config, choices, methods):
        self.streams = {(i, seat): random.Random(json.dumps([seed, config, i, seat]))
                        for i in range(len(choices)) for seat in ('corp', 'runner')}
        self.draw, self.sample = methods
        self.at = [0]*len(choices)
        self.choices = choices
        self.edits = Counter()
        self.examples = {}

    def compare(self, rows, scores):
        seats = [(int(i), ('corp', 'runner')[s]) for i, s in rows[:, :2]]
        draws = self.draw(seats, self.streams)
        left, right = [self.sample(score, seats, self.streams, draws) for score in scores]
        for j, (i, side) in enumerate(seats):
            k = self.at[i]
            self.at[i] += 1
            logged = self.choices[i][k]
            require(0 <= left[j] < rows[j, 4] and 0 <= right[j] < rows[j, 4], 'Invalid sampled action')
            for label, changed in [('dense_vs_recorded', left[j] != logged),
                                   ('candidate_vs_recorded', right[j] != logged),
                                   ('candidate_vs_dense', right[j] != left[j])]:
                if changed:
                    self.edits[label] += 1
                    self.examples.setdefault(label, (i, side, k, logged, left[j], right[j]))

    def finish(self):
        require(self.at == [len(picks) for picks in self.choices], 'Incomplete sampling')
        return dict(changed=self.edits, first=self.examples)


class Packets:
    """Reuse the indexed uploader. The decoder ran once, before routing."""
    def __init__(self, games, *, pinned):
        self.driver = SimpleNamespace(active=set(), started=0, jobs=range(games))
        self.hook = Hook(self, self.driver, pinned=pinned)

    def rows(self, header, body):
        return self.entries

    def stage(self, header, body, rows):
        for j in range(HEADER.unpack(header)[3]):
            self.driver.active.remove(struct.unpack_from('<I', body, 16*j)[0])
        # Hook.stage rebases the offsets in place. Keep the original
        # descriptors independent of the upload and of the next callback.
        self.entries = rows.copy()
        self.hook.stage(header, body)
        return self.hook.packet, self.hook.stats[:3]


class Capture(RolloutGraphs):
    """Private activation buffers per shape and arm. No optimizer or shared GRU."""
    def __init__(self, net, history, key, route):
        super().__init__(net, True, compact=True)
        self.layout = Compact(key, history)
        self.maps = [torch.empty_like(x, device=history.device) for x in route[1:]] if route else None
        self.run = incoming(graph.forward) if route else graph.forward
        self.capture = None
        self.elapsed = []
        self.start = torch.cuda.Event(enable_timing=True)
        self.end = torch.cuda.Event(enable_timing=True)

    def _forward(self, inputs, *, capture=False):
        routing = graph.gather(inputs[1], *self.maps) if self.maps else None
        return self.run(self.net, inputs, routing)

    def step(self, packet, shape, route, dynamic):
        n, _, _ = shape
        block = self.layout
        require((self.maps is None) == (route is None), 'Changed graph mode')
        warm = self.capture is not None
        if warm:
            self.start.record()
        block.upload(packet, *shape)
        block.scatter()
        if self.maps:
            for gpu, cpu in zip(self.maps, route[1:], strict=True):
                gpu.copy_(cpu, non_blocking=True)
        if dynamic:
            out = self._forward(block.static)
        else:
            if self.capture is None:
                self.capture = self._capture(block.static)
            _, g, out = self.capture
            g.replay()
        block.history.index_copy_(0, block.index[:n], out[3][:n])
        if warm:
            self.end.record()
        return out, warm

    def collect(self):
        self.elapsed.append(self.start.elapsed_time(self.end))


class Encounter:
    def __init__(self, net, choices, *, actor=Capture):
        self.actor = actor
        self.net = net
        self.choices = choices
        self.packets = Packets(432, pinned=net.device.type == 'cuda')
        self.histories = [torch.zeros(864, 192, device=net.device) for _ in range(2)]
        self.pairs = {}
        self.count = 0
        self.first = None
        self.affected = Counter()
        self.maxima = [0.]*4

    def __call__(self, header, body, rows, route):
        packet, shape = self.packets.stage(header, body, rows)
        n, _, width = shape
        key = bucket(*shape, compact=True)
        require(route is None or route[0] == key, 'Wrong route shape')
        group = key, route is not None
        if group not in self.pairs:
            pair = [self.actor(self.net, history, key or shape, plan)
                    for history, plan in zip(self.histories, (None, route), strict=True)]
            if key:
                self.pairs[group] = pair
        else:
            pair = self.pairs[group]
        # Both live histories advance once. Alternating the submission order
        # does not change the tape or either party's current observation.
        outputs = [None, None]
        for i in ((0, 1) if self.count % 2 == 0 else (1, 0)):
            outputs[i], warm = pair[i].step(packet, shape, route if i else None, key is None)
        actions = pair[0].layout.static[2]
        expected = torch.as_tensor(2*rows[:, 0]+rows[:, 1], dtype=torch.int64)
        require(all(torch.equal(c.layout.index[:n].cpu(), expected) for c in pair), 'Changed history slots')
        require(torch.equal((actions[:n, :, 1] != 0).sum(dim=1).cpu(), torch.as_tensor(rows[:, 4])),
                'Changed legal menu count')
        check = graph.compare(outputs, actions, n)
        # Synchronous score copies finish reading both pinned buffers before
        # the next simulator frame can recycle them.
        self.choices.compare(rows, [drift.scores(out, n, width, 1.) for out in outputs])
        if warm:
            for c in pair:
                c.collect()
        diffs = [*check['max_abs'], check['belief_max_abs']]
        if any(diffs):
            self.affected[str(group)] += 1
            if self.first is None:
                self.first = dict(frame=self.count, shape=shape, packed=bool(route), check=check)
            self.maxima = list(map(max, self.maxima, diffs))
        self.count += 1

    def finish(self):
        result = self.choices.finish()
        times = {}
        for (key, packed), (left, right) in self.pairs.items():
            require(len(left.elapsed) == len(right.elapsed), 'Unpaired CUDA times')
            times[str((key, packed))] = dict(warm=len(left.elapsed), dense_ms=sum(left.elapsed),
                                             candidate_ms=sum(right.elapsed))
        return dict(frames=self.count, drift_frames=self.affected, first_drift=self.first,
                    max_logit_value_memory_belief=self.maxima, sampling=result, warm_pairs=times,
                    exact=not self.affected and not result['changed'])


def report(directory, name, exe, weight, library):
    require(digest(library.read_bytes()) == dispatch.ROUTER and graph.digest(weight) == dispatch.WEIGHTS[name]
            and graph.digest(Path(graph.__file__)) == drift.BENCH
            and graph.digest(Path(graph.model.__file__)) == drift.MODEL, 'Unexpected experiment inputs')
    parts = [(directory/(name+'-'+key+'.json')).read_bytes() for key in dispatch.MEMBERS]
    dispatch.task(name, exe, parts)
    config = json.loads(parts[0])
    seed, calls, _, _ = dispatch.SCHEDULE[name]
    methods = sampler((HERE/'arena.py').read_text(encoding='utf8'))
    choices = PairedChoices(seed, config['seed'], json.loads(parts[1]), methods)
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    torch.manual_seed(seed)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    schema = torch.load(weight, map_location='cpu', weights_only=True)['schema']
    net, _ = graph.model.load(weight, schema, 'cuda')
    net.eval().requires_grad_(False)
    require(net.width == 192 and net._index_mode == 'dense' and net.relation is None, 'Unexpected policy')
    with torch.inference_mode(), torch.autocast('cuda', torch.bfloat16, cache_enabled=False):
        consume = Encounter(net, choices)
        proof = dispatch.replay(name, exe, parts, library, consume=consume, pinned=True)
        result = consume.finish()
    require(result['frames'] == calls, 'Incomplete forward coverage')
    return dict(device=torch.cuda.get_device_name(), torch=torch.__version__, numpy=np.__version__,
                peak_bytes=torch.cuda.max_memory_allocated(), proof=proof, **result)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('name', choices=dispatch.SCHEDULE)
    cli.add_argument('exe', type=Path)
    cli.add_argument('weight', type=Path)
    cli.add_argument('library', type=Path)
    print(json.dumps(report(**vars(cli.parse_args())), allow_nan=False))
