"""E1300. Matched CPU self-play with learned Runner options on a frozen policy.

Run option_play.py from operator game/ with CUDA hidden. Updates see only
features captured before the action and credit from TS-verified outcomes.
This small rehearsal is not a development panel or the cloud PPO recipe.
"""
from argparse import ArgumentParser
from contextlib import ExitStack
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
from random import Random
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from native import Manual, POLICY_LIMIT
from native_audit import audit_games
from native_forward import Forward
from opening_pairs import source, save, row_state
from opening_shift import observers, policies
from option_clock import credit
from option_execution import Execution, RESET
from option_policy import Options, objective
from plan_actions import menu
from plan_actions import checked, source as registration, ACTOR
from plan_features import main_menu


DURATIONS = (0, 1, 2)


def sample(logp, rng):
    cdf = np.exp(logp.astype(float)).cumsum()
    require(len(cdf) and np.isfinite(logp).all() and abs(cdf[-1]-1.) < 1e-5, 'Bad legal probabilities')
    return int(np.searchsorted(cdf[:-1], rng.random()*cdf[-1], side='right'))


class Seats:
    """One plan stream per game, independent of all move and chance draws."""
    def __init__(self, duration, head, seed, n):
        self.mode = duration
        self.duration = 2 if duration == RESET else duration
        self.head = head
        self.clocks = [Execution(duration, f'{seed}/plan/{i}') for i in range(n)]
        self.records = [[] for _ in range(n)]

    def decide(self, games, turns, features):
        context = features['context']
        manager = self.head.manager(context).log_softmax(1)
        decisions = [self.clocks[i].decide(t, row) for i, t, row in
                     zip(games, turns, manager.numpy(), strict=True)]
        option, boundary, old_manager_logp, original = map(torch.tensor, zip(*decisions, strict=True))
        logits, values, plan, before = self.head(**features, option=option)
        require(torch.equal(plan.log_softmax(1), manager), 'Inconsistent plan distribution')
        return logits, dict(**features, option=option, plan=original, boundary=boundary, old_manager_logp=old_manager_logp,
                            value=values, manager_value=before, turn=torch.tensor(turns))

    def append(self, games, actions, lengths, data, logp):
        for j, (i, a, n) in enumerate(zip(games, actions, lengths, strict=True)):
            # Clone only the unpadded legal set and break all references to
            # the full model's temporary batch.
            row = {k: (v[j, :n] if k in ('moves', 'logits') else v[j]).clone() for k, v in data.items()}
            self.records[i].append(dict(**row, old_logp=logp[j, a].clone(), action=torch.tensor(a)))

    def credited(self, ends):
        rows, plans, spanning, repeated = [], [], 0, 0
        for trajectory, end in zip(self.records, ends, strict=True):
            if not trajectory:
                continue
            def array(key):
                return torch.stack([r[key] for r in trajectory]).numpy()
            turns, ids, first = map(array, ('turn', 'plan', 'boundary'))
            executed = array('option')
            require(np.array_equal(ids[first], executed[first]), 'Wrong opening plan')
            terms = credit(turns, ids, first, array('value'), array('manager_value'),
                           1 if end['winner'] == 'runner' else -1, self.duration)
            for start, stop in zip(np.flatnonzero(first), [*np.flatnonzero(first)[1:], len(first)], strict=True):
                second = turns[start:stop] > turns[start]
                codes = executed[start:stop]
                require((codes[~second] == ids[start]).all() and
                        (len(set(codes[second])) <= 1 if self.mode == RESET else (codes == ids[start]).all()),
                        'Unexpected change in executor plan')
                spanning += int(turns[start] != turns[stop-1])
                repeated += int(stop-start > 1)
                plans.append(int(ids[start]))
            for j, row in enumerate(trajectory):
                inputs = {k: v for k, v in row.items() if k not in ('value', 'manager_value', 'turn', 'plan')}
                rows.append(dict(**inputs, **{k: torch.tensor(v[j]) for k, v in terms.items()}))
        require(rows and len(plans), 'Missing Runner mains')
        return rows, dict(mains=len(rows), plans=len(plans), repeated=repeated, spanning=spanning,
                          options=np.bincount(plans, minlength=4).tolist())


def batch(rows):
    def collect(key):
        values = [r[key] for r in rows]
        if key in ('moves', 'logits'):
            pad = -torch.inf if key == 'logits' else 0.
            return torch.nn.utils.rnn.pad_sequence(values, batch_first=True, padding_value=pad)
        return torch.stack(values)
    return {k: collect(k) for k in rows[0]}


@torch.no_grad()
def rollout(path, net, heads, initial):
    work = json.loads(path.read_bytes())
    seed, n = work['seed'], work['games']
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    config = dict(version=2, parallel=n, maxSteps=POLICY_LIMIT, seed=seed)
    streams = {(i, s): Random(f'{seed}/move/{i}/{s}') for i in range(n) for s in ('corp', 'runner')}
    seats = [Seats(d, head, seed, n) for d, head in heads.items()]
    require(initial or len(seats) == 1, 'Cannot share games after policies diverge')
    forward = Forward(net, None, n, optimized=True)
    sim = Manual(path, source.EXE, shadow=True)
    ends = [None]*n
    context, moves = [], []
    with ExitStack() as stack:
        for layer, dest in ((net.value, context), (net.policy[-1], moves)):
            hook = layer.register_forward_pre_hook(lambda m, args, out=dest: out.append(args[0]))
            stack.callback(hook.remove)
        driver = stack.enter_context(sim([], config, jobs, None))
        while driver.remaining[0]:
            frame = driver.receive(0)
            for end in frame['results']:
                i = end['i']
                require(ends[i] is None and end['winner'] in ('corp', 'runner'), 'Invalid terminal')
                ends[i] = end
            items = frame['batch']
            if not items:
                require(not driver.remaining[0], 'Missing frame')
                break
            base, values, _, _ = forward.step(items, bf16=False)
            require(len(moves) == len(context) == 1 and len(items) == len(driver.pending),
                    'Unexpected readout')
            z, x = moves.pop(), context.pop()
            logits = base.clone()
            selected, turns, games, lengths = [], [], [], []
            for j, (item, (i, width)) in enumerate(zip(items, driver.pending, strict=True)):
                require(i == item['i'] and int.from_bytes(item['row'][2:4], 'little') == width, 'Wrong menu')
                if item['side'] == 'runner' and width > 1 and main_menu(row_state(item)):
                    require(len(menu(np.frombuffer(item['row'], dtype='<i2'))) == width, 'Invalid Runner menu')
                    selected.append(j)
                    games.append(i)
                    lengths.append(width)
                    turns.append(int(row_state(item)[2]))
            if selected:
                features = dict(context=x[selected], moves=z[selected], logits=base[selected],
                                base_value=values[selected])
                records = []
                for player in seats:
                    conditional, record = player.decide(games, turns, features)
                    if initial:
                        require(torch.equal(conditional, features['logits'])
                                and torch.equal(record['value'], features['base_value'])
                                and torch.equal(record['manager_value'], features['base_value']),
                                'Changed cold policy or value')
                    logits[selected] = conditional
                    records.append(record)
            logp = logits.log_softmax(1)
            answers = [sample(logp[j, :width].numpy(), streams[i, item['side']]) if width > 1 else 0
                       for j, (item, (i, width)) in enumerate(zip(items, driver.pending, strict=True))]
            if selected:
                for player, record in zip(seats, records, strict=True):
                    player.append(games, [answers[j] for j in selected], lengths, record, logp[selected])
            driver.send(0, answers)
    audits = audit_games(path, 'bun', 2, ends, sim.trace, sim.digests)
    require(len(audits) == n, 'Missing verification')
    return seats, dict(games=n, wins=sum(e['winner'] == 'runner' for e in ends),
                       steps=sum(e['steps'] for e in ends), audits=audits, trace=sim.trace, ends=ends)


def create():
    net = Options()
    return net, torch.optim.Adam(net.parameters(), lr=.0003)


def resume(learner):
    """Require an independent, weights-only round trip before the next rollout."""
    stream = BytesIO()
    torch.save([part.state_dict() for part in learner], stream)
    fresh = create()
    for obj, state in zip(fresh, torch.load(BytesIO(stream.getvalue()), map_location='cpu', weights_only=True),
                          strict=True):
        obj.load_state_dict(state)
    require(all(torch.equal(a, b) for a, b in zip(learner[0].parameters(), fresh[0].parameters(), strict=True)),
            'Changed option checkpoint')
    return fresh


@torch.no_grad()
def verify(net, rows):
    # Recover both behavior probabilities from an arbitrary padded grouping.
    # Also ask how much changing only the internal plan changes the next main.
    error, movement, dependence = 0., 0., 0.
    for start in range(0, len(rows), 128):
        b = batch(rows[start:start+128])
        def predict(choice):
            return net(b['context'], b['moves'], b['logits'], b['base_value'], choice)
        z, _, manager, _ = predict(b['option'])
        executed = z.log_softmax(1).gather(1, b['action'][:, None]).flatten()
        plan = manager.log_softmax(1).gather(1, b['option'][:, None]).flatten()
        error = max(error, float((executed-b['old_logp']).abs().max()),
                    float(((plan-b['old_manager_logp'])*b['boundary']).abs().max()))
        p = z.softmax(1)
        movement += float((p-b['logits'].softmax(1)).abs().sum())/2
        alternatives = torch.stack([predict(torch.full_like(b['option'], k))[0].softmax(1) for k in range(4)])
        dependence += float((alternatives-alternatives.mean(0)).abs().sum())/8
    require(error < .0001, 'Behavior replay mismatch')
    return dict(error=error, movement=movement/len(rows), dependence=dependence/len(rows))


def update(learner, rows, step):
    net, optimizer = learner
    rng = Random(f'E1300/batches/{step}')
    info = verify(net, rows)
    before = [p.detach().clone() for p in net.parameters()]
    epochs = []
    for _ in range(2):
        order = list(range(len(rows)))
        rng.shuffle(order)
        stats = []
        for start in range(0, len(rows), 256):
            b = batch([rows[j] for j in order[start:start+256]])
            optimizer.zero_grad(set_to_none=True)
            loss, metrics = objective(net, b)
            require(torch.isfinite(loss), 'Non-finite PPO loss')
            loss.backward()
            norm = torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
            optimizer.step()
            stats.append((float(metrics['kl']), float(metrics['manager_kl']), float(norm)))
        epochs.append(dict(steps=len(stats), peak=np.max(stats, axis=0).tolist()))
    change = sum(float((p.detach()-old).square().sum()) for p, old in
                 zip(net.parameters(), before, strict=True))**.5
    require(change > 0 and np.isfinite(change), 'No update')
    return dict(**info, epochs=epochs, change=change)


def run(slot, games, blocks, folder, *, paired=False):
    root = Path('.neural').absolute()
    require(root.resolve(strict=True) == root and folder.name == str(folder)
            and folder.name.startswith('options-e1300-') and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and not torch.cuda.is_available() and os.environ.get('TRACE7_WIRE_LISTS', '0') != '1',
            'Expected a new local CPU rehearsal')
    require(slot in range(4) and 4 <= games and 2 <= blocks and games*blocks <= 286, 'Invalid pilot size')
    torch.manual_seed(1300)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    checked(source.EXE, ACTOR)
    where, files, _ = registration(root, slot)
    spec = json.loads(checked(where/'work.json', files['work.json']))
    indices = [i for i in range(430) if i%3]
    Random('E1300/registrations').shuffle(indices)
    parent = list(observers(root, slot))[-1][1]
    net = list(policies(root, slot))[-1]
    modes = (2, RESET) if paired else DURATIONS
    learners = {d: create() for d in modes}
    require(all(all(torch.equal(a, b) for a, b in zip(head.parameters(), learners[modes[0]][0].parameters(), strict=True))
                for head, _ in learners.values()), 'Unmatched initialization')
    dest = root/folder
    dest.mkdir()
    summary = []
    for step in range(blocks):
        chosen = indices[games*step:games*(step+1)]
        work = dict(spec, seed=f'E1300/{slot}/{step}', games=games, parallel=games,
                    pairs=[spec['pairs'][i] for i in chosen])
        path = dest/f'work-{step}.json'
        save(path, work)
        for arms in ([modes] if not step else [(d,) for d in modes]):
            players, evidence = rollout(path, net, {d: learners[d][0] for d in arms}, step == 0)
            checked(source.EXE, ACTOR)
            save(dest/f'accepted-{step}-{arms[0]}.json', evidence)
            reference = None
            for player in players:
                d = player.mode
                rows, count = player.credited(evidence['ends'])
                if paired and step == 0:
                    # All manager inputs, plans, draws and targets agree.
                    # Only non-boundary executor indices are allowed to change.
                    current = batch(rows)
                    if reference is not None:
                        start = current['boundary']
                        require(all(torch.equal(v, reference[k]) for k, v in current.items() if k != 'option')
                                and torch.equal(current['option'][start], reference['option'][start]),
                                'Different starting comparison')
                    reference = current
                log = update(learners[d], rows, step)
                learners[d] = resume(learners[d])
                result = dict(step=step, duration=d, wins=evidence['wins'], steps=evidence['steps'],
                              **count, **log)
                print(json.dumps(result, allow_nan=False), flush=True)
                summary.append(result)
    if paired:
        for d, (head, opt) in learners.items():
            with (dest/f'head-{d}.pt').open('xb') as stream:
                torch.save(dict(mode=d, parent=parent, blocks=blocks, model=head.state_dict(),
                                optimizer=opt.state_dict()), stream)
    report = dict(learner=parent, slot=slot, games=games, blocks=blocks, summary=summary,
                  evidence={p.name: sha256(p.read_bytes()).hexdigest() for p in dest.iterdir()})
    if paired:
        report.update(experiment='E1301', torch=str(torch.__version__), actor=ACTOR,
                      modules={k: sha256(Path(__file__).with_name(k).read_bytes()).hexdigest()
                               for k in ('option_play.py', 'option_execution.py',
                                         'option_clock.py', 'option_policy.py')})
    save(dest/'report.json', report)
    print(sha256((dest/'report.json').read_bytes()).hexdigest())


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--slot', type=int, default=0)
    cli.add_argument('--games', type=int, default=16)
    cli.add_argument('--blocks', type=int, default=2)
    cli.add_argument('--paired', action='store_true', help='E1301 control with identical manager clock')
    run(**vars(cli.parse_args()))
