"""E1006. Offline integration for the E991 worker, with no live assignment.

Instrument only the signed worker source. Keep queue_native's existing
publication boundary. The .ready.json marker authenticates one combined
model, optimizer and replay checkpoint plus the matching RNG states.
"""
from contextlib import contextmanager
from hashlib import file_digest
from pathlib import Path
from unittest.mock import patch

import anchor_capture
from anchor_memory import Memory, _check, _hash
from anchor_refresh import Replay
from model import state_width


def digest(path):
    with path.open('rb') as f:
        return file_digest(f, 'sha256').hexdigest()


def source(native, arena, arms):
    """Return source bytes for an isolated fork. Bind both arms before deployment."""
    raw = anchor_capture.enable_order(native, arena)
    _check(type(arms) is dict and len(arms) >= 2
           and all(type(k) is tuple and len(k) == 2 and type(k[0]) is int and k[0] >= 0
                   and k[1] in ('lane0', 'lane1') for k in arms)
           and all(type(v) is tuple and len(v) == 2 and _hash(v[0]) and type(v[1]) is float
                   and 0 <= v[1] <= .3 for v in arms.values()), 'Invalid replay assignment')
    for seed in {k[0] for k in arms}:
        pair = [v for k, v in arms.items() if k[0] == seed]
        _check(len(pair) == 2 and pair[0][0] == pair[1][0]
               and min(v[1] for v in pair) == 0. and max(v[1] for v in pair) > 0.,
               'Expected a shared parent and paired coefficients')
    def change(before, after):
        nonlocal raw
        _check(raw.count(before.encode()) == 1, 'Changed E991 delivery boundary')
        raw = raw.replace(before.encode(), after.encode())
    change('    del parent_state', '    from anchor_cycle import Cycle\n'
           f'    history = Cycle.load(args, model, parent_state, {dict(sorted(arms.items()))!r})\n'
           '    del parent_state')
    change('        del prepared, trajectories',
           '        history.admit(i, sequences, trajectories, sim, results, checked)\n'
           '        del prepared, trajectories')
    change('                    metrics = ordered.run(',
           '                    with history.epoch(pass_index, model, opt):\n'
           '                        metrics = ordered.run(')
    change('            save(args.output /', '            extra["history"] = history.finish(i)\n'
           '            save(args.output /')
    change('dict(warm_rate=warm, shared=shared,', 'dict(warm_rate=warm, shared=shared, history=history.last,')
    compile(raw, '<history-worker>', 'exec')
    return raw


class Cycle:
    def __init__(self, folder, memory, coefficient):
        _check(type(coefficient) is float and 0 <= coefficient <= .3, 'Invalid historical coefficient')
        self.folder = Path(folder)
        self.memory = memory
        self.coefficient = coefficient
        self.pending = self.last = None
        self.passes = []

    @classmethod
    def load(cls, args, net, state, arms, *, games=432, keep=16):
        initial, coefficient = arms[args.seed, args.output.name]
        metadata = state['metadata']
        _check(metadata['teacher_free'] is True and args.epochs == 2
               and digest(args.checkpoint) == initial, 'Changed initial replay learner')
        expected = dict(lineage=initial, seed=args.seed, width=state_width(net), games=games, keep=keep)
        if 'history' in metadata:
            old = metadata['history']
            cursor = old['cursor']
            _check(type(cursor) is int and cursor > 0 and state['step'] == 2*cursor
                   and old['beta'] == coefficient and metadata['source'] == str(args.checkpoint)
                   and metadata['games'] == cursor*games, 'Changed replay treatment or cursor')
            memory = anchor_capture.restore(old['payload'], old['sha256'], cursor=cursor, **expected)
            _check(old['parent'] == memory.history[-1].policy and old['verdict'] == memory.history[-1].verdict,
                   'Changed behavior or verdict')
        else:
            memory = Memory(**expected)
        return cls(args.output, memory, coefficient)

    def admit(self, i, sequences, trajectories, sim, results, report):
        _check(self.pending is None and self.memory.cursor == i and report['streamed'] is True
               and not self.passes and set(report['disputed']) <= set(report['replayed']),
               'Incomplete verification or wrong replay clock')
        policy = digest(self.folder/f'{i-1:04d}.pt') if i else self.memory.lineage
        self.pending = anchor_capture.accept(self.memory, i, policy, sequences, trajectories,
                                             sim, results, report['checked'])

    @contextmanager
    def epoch(self, index, learner, optimizer, *, plan=None):
        if plan is None:
            from encoder_graph import Plan as plan
        _check(self.pending is not None and index == len(self.passes) and index in (0, 1),
               'Wrong historical pass')
        original = plan.update
        run, owner, applied = None, None, 0

        def step(*_):
            nonlocal applied
            _check(run is not None and run.count == applied+1, 'Unexpected optimizer step')
            applied += 1

        def deliver(instance, net, opt, blocks, *args, **kwargs):
            nonlocal run, owner
            schedule = kwargs['resident']
            if run is None:
                owner = schedule
                run = Replay(self.memory, self.memory.cursor, index, len(schedule.chunks), self.coefficient)
            _check(learner is net and opt is optimizer and owner is schedule
                   and run.count == applied == schedule.next and schedule.chunks[applied] is blocks,
                   'Out of order historical update')
            result = original(instance, net, opt, blocks, *args, **kwargs)
            _check(schedule.next == applied+1, 'Missing encoder gradient')
            # Both eager and graph forwards have now restored net.forward.
            # No clipping, Adam or warm-up capture occurs in this hook.
            run.apply(net)
            return result

        with patch.object(plan, 'update', deliver), optimizer.register_step_post_hook(step):
            yield
        _check(run is not None and applied == run.steps, 'Missing PPO updates')
        self.passes.append(run.finish())

    def finish(self, i):
        _check(self.pending is not None and i == self.memory.cursor and len(self.passes) == 2
               and self.passes[0]['steps'] == self.passes[1]['steps'], 'Incomplete two-pass update')
        payload, sha = self.pending.snapshot()
        generation = self.pending.history[-1]
        self.last = dict(cursor=i+1, beta=self.coefficient, sha256=sha, size=len(payload),
                         parent=generation.policy, verdict=generation.verdict, passes=self.passes)
        self.memory, self.pending, self.passes = self.pending, None, []
        return dict(self.last, payload=payload)
