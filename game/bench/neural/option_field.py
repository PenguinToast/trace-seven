"""E1307. Freeze the E1305 learners. Intervene only on Runner plan selection.

From operator game/, run option_field.py ARM on a CPU with the pinned
E1305 reports. There are no PPO updates. Read only completed, independently
replayed fields in option_field_results.py.
"""
from argparse import ArgumentParser
from contextlib import contextmanager
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from random import Random
import sys
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from option_clock import Clock
from plan_learning import pilot, cpu, schedule, SLOT, BLOCKS, N, BATCHES, work, check_plain
from plan_dependence import dependence, on_menus
from span_window import _bind


ARMS = ('hold', 'redraw', 'fixed', 'reset', 'plain', 'parent')
PINS = {
    'hold': '7543c5b7a0fe66f41057c5cbe20d6b26f159832f3708c63b7f0660160d8cd453',
    'plain': '7a3f7f2892297142032619a35edf0c3ece3bac21313c8ad3dd36851ebcdd68b2',
    'reset': 'fe38b083ab8ce52af15cad2137280768785a825fb9077375143d8992484685e6',
}
DEALS = 430
EXTRA = {'average': 'e1309', 'grouped': 'e1311'}


class Redraw:
    """An independent second code from the *opening* distribution.

    This changes the link to the first sampled code. The second-turn
    distribution is not conditioned on first-turn actions. Use at test
    time only, with the frozen Hold manager and executor.
    """
    def __init__(self, seed):
        self.clock = Clock(2, seed)
        self.rng = Random(seed+'/redraw')
        self.other = None

    def decide(self, turn, logp):
        code, first, old = self.clock.choose(turn, logp)
        if first:
            self.other = pilot.sample(logp, self.rng)
        return (self.other if turn > self.clock.anchor else code), first, old, code


def heads(root, parent, spec, pairs, *, extra=None):
    """Verify the three training populations and step budgets before scoring."""
    result = {}
    cold = None
    pins = dict(PINS)
    for arm, pin in (extra or {}).items():
        pins.update(training_pins(arm, pin))
    for mode in pins:
        where = root/f"plan-learning-{EXTRA.get(mode, 'e1305')}-{mode}"
        report = json.loads(pilot.checked(where/'report.json', pins[mode]))
        logs = report['summary']
        require(report['parent'] == parent and report['actor'] == pilot.ACTOR
                and report['torch'] == str(torch.__version__) and report['arm'] == mode
                and len(logs) == BLOCKS, 'Changed training report')
        files = report['files']
        for step, log in enumerate(logs):
            assignment = pilot.checked(where/f'work-{step}.json', files[f'work-{step}.json'])
            verified = pilot.checked(where/f'accepted-{step}.json', files[f'accepted-{step}.json'])
            observed = json.loads(verified)
            require(json.loads(assignment) == work(spec, pairs, step)
                    and json.loads(pilot.checked(where/f'update-{step}.json', files[f'update-{step}.json'])) == log
                    and log['step'] == step and log['batches'] == 2*BATCHES
                    and observed['steps'] == log['steps'] and observed['wins'] == log['wins']
                    and len(observed['trace']) == len(observed['audits']) == observed['games'] == N,
                    'Changed on-policy sample')
            if step == 0:
                require(cold is None or verified == cold, 'Different initial behavior')
                cold = verified
        name = f'head-{BLOCKS-1}.pt'
        data = torch.load(BytesIO(pilot.checked(where/name, files[name])), map_location='cpu', weights_only=True)
        require(data['mode'] == mode and data['parent'] == parent and data['step'] == BLOCKS-1
                and all(s['step'].item() == BLOCKS*2*BATCHES for s in data['optimizer']['state'].values()),
                'Wrong learned head')
        head, _ = pilot.create()
        head.load_state_dict(data['model'])
        result[mode] = head.eval().requires_grad_(False)
        if mode == 'plain':
            check_plain(head)
        if mode == 'hold':
            result['redraw'] = head
            # Sample once per ordinary two-turn window with the empirical
            # E1305 marginal frequencies, independent of the current board.
            fixed = result['fixed'] = deepcopy(head)
            marginal = torch.tensor([row['options'] for row in logs]).sum(0)
            require(marginal.min() > 0 and marginal.sum() == sum(row['plans'] for row in logs),
                    'Incomplete plan counts')
            fixed.preference.zero_()
            fixed.bias.copy_(marginal.float().log())
    result['parent'] = pilot.create()[0].eval().requires_grad_(False)
    return result


def rollout(path, net, head, arm):
    """Record the global trace offset of each Runner main before sending its choice."""
    trace = []

    class Marked(pilot.Manual):
        @contextmanager
        def __call__(self, *args):
            with super().__call__(*args) as driver:
                trace.extend(driver.trace)
                yield driver

    class Seated(pilot.Seats):
        def __init__(self, mode, head, seed, count):
            super().__init__(mode, head, seed, count)
            self.events = [[] for _ in range(count)]
            if arm == 'redraw':
                self.clocks = [Redraw(f'{seed}/plan/{i}') for i in range(count)]

        def append(self, games, actions, lengths, data, logp):
            super().append(games, actions, lengths, data, logp)
            for j, (i, action) in enumerate(zip(games, actions, strict=True)):
                self.events[i].append([len(trace[i]), action, int(data['turn'][j]), int(data['plan'][j]),
                                       int(data['option'][j]), bool(data['boundary'][j])])

    play = torch.no_grad()(_bind(pilot.rollout.__wrapped__, Seats=Seated, Manual=Marked))
    mode = pilot.RESET if arm in ('reset', 'redraw') else 2
    (player,), evidence = play(path, net, {mode: head}, arm == 'parent')
    for events, tape in zip(player.events, evidence['trace'], strict=True):
        require(all(tape[offset] == move for offset, move, *_ in events), 'Wrong main offset')
    return player, dict(evidence, mains=player.events)


def field(spec, pairs, start):
    rows = pairs[start:start+N]
    require(start in range(0, DEALS, N) and len(pairs) == DEALS, 'Wrong field')
    return dict(spec, seed=f'E1307/paired/{start}', games=len(rows), parallel=len(rows), pairs=rows)


def training_pins(arm, pin):
    if arm in ARMS:
        require(pin is None, 'Unexpected extra report')
        return PINS
    require(arm in EXTRA and isinstance(pin, str) and len(pin) == 64, 'Expected additional report digest')
    return {**PINS, arm: pin}


def directory(root, arm):
    return root/f"plan-field-{EXTRA.get(arm, 'e1307')}-{arm}"


def run(arm, learning_pin=None):
    inputs = training_pins(arm, learning_pin)
    root = cpu()
    spec, pairs, deals = schedule(root)
    net = list(pilot.policies(root, SLOT))[-1]
    parent = list(pilot.observers(root, SLOT))[-1][1]
    models = heads(root, parent, spec, pairs, extra={arm: learning_pin} if arm in EXTRA else None)
    dest = directory(root, arm)
    dest.mkdir()
    logs = []
    tick = perf_counter()
    for start in range(0, DEALS, N):
        path = dest/f'work-{start}.json'
        pilot.save(path, field(spec, deals, start))
        player, evidence = rollout(path, net, models[arm], arm)
        pilot.checked(pilot.source.EXE, pilot.ACTOR)
        rows, counts = player.credited(evidence['ends'])
        info = pilot.verify(player.head, rows)
        pilot.save(dest/f'accepted-{start}.json', evidence)
        # The redraw control is neither uniform reset nor carry. Only
        # diagnose learned behaviors with their true priors.
        if arm in ('hold', 'reset', *EXTRA):
            info.update(own=dependence(player), other=on_menus(player, models['reset' if arm == 'hold' else 'hold']))
        logs.append(dict(start=start, games=evidence['games'], wins=evidence['wins'], **counts, **info))
        print(start, evidence['steps'], round(perf_counter()-tick, 1), flush=True)
    files = {p.name: sha256(p.read_bytes()).hexdigest() for p in dest.iterdir()}
    pilot.save(dest/'report.json', dict(arm=arm, parent=parent, inputs=inputs, actor=pilot.ACTOR,
                                        summary=logs, files=files, seconds=perf_counter()-tick))
    print(sha256((dest/'report.json').read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('arm', choices=(*ARMS, *EXTRA))
    cli.add_argument('--learning-pin')
    run(**vars(cli.parse_args()))
