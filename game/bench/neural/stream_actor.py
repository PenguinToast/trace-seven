"""One fixed, unrepaired E428 opening update in the E470 packed actor.

Load a separate eval policy and construct and warm the actor before starting
the learner. Only the actor thread calls run(). Keep deterministic algorithm
and allocation settings fixed for the whole process. The timed interval
includes packing, deferred wire hashing, score readback, sampling and recording,
but no simulation, TS execution, credit or learner work.
"""
from contextlib import nullcontext
from hashlib import sha256
import json
from pathlib import Path
import random
from time import perf_counter

import torch

from actor_speed import OrderedForward
from arena import _decide
from inference import bucket
from native import _prepare_credit
from native_replay import replay


def _require(ok, reason):
    if not ok:
        raise ValueError('Stream actor: '+reason)


def _tape(path, exe, seed):
    marker = json.loads(path.with_suffix('.ready.json').read_bytes())

    def read(suffix):
        raw = path.with_suffix(suffix).read_bytes()
        _require(sha256(raw).hexdigest() == marker['files'][suffix], 'changed tape '+suffix)
        return json.loads(raw)

    schedule, audit = read('.json'), read('.audit.json')
    choices = read('.choices.json')
    args = marker['identity']['args']
    record, = [x for x in marker['log'] if 'rollout_sha256' in x]
    graphs, = [x for x in marker['log'] if 'graphs' in x]
    games = schedule['games']
    _require(type(seed) is int and args[args.index('--seed')+1] == str(seed)
             and record['iteration'] == 0 and record['teacher_free'] is True
             and schedule['mode'] == 'policy' and schedule['forced_passes'] and schedule['current_links']
             and not audit['replayed'] and not audit['disputed'] and not graphs['oom']
             and games == record['games'] == len(audit['checked']) == len(choices) > 0,
             'expected first, unrepaired Scratch update and matching policy seed')
    frames = []
    proof = replay(path, exe, observe=frames.append)
    _require(proof['complete'] == games and not proof['recovered']
             and proof['rows'] == sum(map(len, frames)) == sum(map(len, choices))
             and len(frames) == graphs['replays'] + graphs['dynamic'],
             'incomplete TS-checked actor replay')
    results = [dict(i=i, winner=row['winner'], steps=row['steps'], forced_passes=row['passes'])
               for i, row in enumerate(audit['checked'])]
    expected = dict(choices_sha256=marker['files']['.choices.json'], rows=proof['rows'], games=games,
                    rollout_sha256=record['rollout_sha256'], behavior_sha256=record['behavior_sha256'],
                    decisions=record['decisions'])
    return schedule['seed'], frames, results, [row['digest'] for row in audit['checked']], expected, graphs


class _Forward(OrderedForward):
    """A missing graph must never initiate a new capture during overlap."""
    frozen = False

    def dispatch(self, state, board, actions, hidden):
        key = bucket(len(state), board.size(1), actions.size(1), compact=True)
        graphs = self.fast if self.ordered else self.stock
        if self.frozen and key is not None and key not in graphs.entries:
            raise ValueError('Stream actor: missing prewarmed graph')
        self.frames[0 if self.ordered else 1 if key else 2] += 1
        return super().dispatch(state, board, actions, hidden)


class StreamActor:
    """Reuse only a frozen policy, graph captures, buffers and verified input frames."""

    def __init__(self, path, exe, net, seed, *, stream=None):
        self.cuda = net.device.type == 'cuda'
        _require(not net.training and net.spec['profile'] == 'manual-compact-9-pass'
                 and net.width == 192 and net.linked and net.relation is None
                 and (stream is not None) == self.cuda, 'expected compact-9 eval policy and matching stream')
        self.stream = stream
        self.seed = seed
        (self.schedule, self.frames, self.results, self.digests, self.expected,
         self.graphs) = _tape(Path(path), exe, seed)
        if stream is not None:
            _require(stream.device == net.device, 'wrong actor device')
            stream.wait_stream(torch.cuda.current_stream(net.device))
        with self._context():
            self.memory = _Forward(net, len(self.results))
        self.routes = None

    def _context(self):
        return torch.cuda.stream(self.stream) if self.cuda else nullcontext()

    def warmup(self, *, with_sequences=False):
        """Capture every needed graph. Optionally retain the exact credited PPO input."""
        _require(self.routes is None, 'already warmed')
        proof, sequences = self._run(None)
        self.memory.frozen = True
        self.routes = tuple(proof['frames'])
        return (proof, sequences) if with_sequences else proof

    def run(self, *, before_verify=None):
        """Replay from zero history. Optional barrier separates timing from CPU verification."""
        _require(self.routes is not None, 'warm up before timing')
        proof, _ = self._run(before_verify)
        return proof

    @torch.inference_mode()
    def _run(self, before_verify):
        memory = self.memory
        _require(not memory.model.training and torch.are_deterministic_algorithms_enabled()
                 and not torch.is_deterministic_algorithms_warn_only_enabled(), 'expected deterministic eval')
        generators, pending = {}, {}
        hashes = [sha256() for _ in self.results]
        trace = [[] for _ in self.results]
        stats = dict(batches=0, neural_steps=0, max_batch=0, pack_s=0., inference_s=0.,
                     sample_record_s=0., readback_bytes=0, overlap_work_s=0.)
        memory.frames = [0, 0, 0]
        memory.stats.clear()
        memory.upload_bytes = 0
        memory.model._catalog = None
        with self._context():
            memory._history.zero_()
            start = perf_counter()
            for batch in self.frames:
                for item in batch:
                    seat = item['i'], item['side']
                    if seat not in generators:
                        generators[seat] = random.Random(json.dumps([self.seed, self.schedule, *seat]))

                # Same wire order and deferred work as native.Driver.drain_hashes and send.
                def drain():
                    for item in batch:
                        digest, data = hashes[item['i']], item['row']
                        digest.update(len(data).to_bytes(4, 'little'))
                        digest.update(data)

                moves = _decide(batch, {'net': memory.model}, memory, pending, generators,
                                True, stats, self.cuda, 1., packed_rollout=True, drain_hashes=drain)
                for item, move in zip(batch, moves, strict=True):
                    i = item['i']
                    trace[i].append(move)
                    hashes[i].update(move.to_bytes(4, 'little'))
            # _decide reads scores + values + pre-action history back on this
            # stream before sampling. No device-wide synchronization is needed.
            end = perf_counter()
        if before_verify is not None:
            before_verify()
        verify = perf_counter()
        entries = sum(len(g.entries) for g in (memory.fast, memory.stock))
        # E428 shared one graph per shape. E470 may use the same shape for
        # both ordered and wide inputs, with separate captures for each.
        _require(not any(getattr(g, 'oom', ()) for g in (memory.fast, memory.stock))
                 and len(memory.fast.entries.keys() | memory.stock.entries.keys()) == self.graphs['graphs']
                 and memory.frames[2] == self.graphs['dynamic']
                 and (self.routes is None or tuple(memory.frames) == self.routes),
                 'different graph coverage or OOM')
        _require([h.hexdigest() for h in hashes] == self.digests, 'sampled trajectory differs from TS evidence')
        for (i, side), trajectory in pending.items():
            trajectory[-1][0][3] = 1 if self.results[i]['winner'] == side else -1
        trajectories = [pending[key] for key in sorted(pending)]
        sequences, _, rollout, behavior, decisions, _ = _prepare_credit(
            self.results, trajectories, len(trace), False, None)
        evidence = dict(choices_sha256=sha256(json.dumps(trace).encode()).hexdigest(),
                        rows=stats['neural_steps'], games=len(trace), decisions=decisions,
                        rollout_sha256=rollout.hexdigest(), behavior_sha256=behavior.hexdigest())
        _require(evidence == self.expected, 'different '+', '.join(
            k for k in evidence if evidence[k] != self.expected[k]))
        return dict(**evidence, **stats, start=start, end=end, wall_s=end-start,
                    verification_s=perf_counter()-verify, upload_bytes=memory.upload_bytes,
                    guard_s=memory.stats['guard_s'], frames=memory.frames, graphs=entries, oom=0), sequences
