"""E1305. Do two-turn options specialize with more verified self-play?

From the CPU operator game directory run plan_learning.py hold, reset
and plain separately. Each job has the same eight sets of 64 training
deals and starts at exactly the frozen Ascent B1 strategy. Results are
training diagnostics. Compare frozen policies on separate deals.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import sys
import tarfile
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import option_play as pilot
import sustain_registration


MODES = ('hold', 'reset', 'plain')
BLOCKS, N, BATCHES = 8, 64, 16
TABLE = '.neural/bounded-ab-source/bench/rust/range.json'
SLOT = 3


def schedule(root):
    """Independent training draws on ordinary registrations. No lessons or panel games."""
    where, pins, _ = pilot.registration(root, SLOT)
    spec = json.loads(pilot.checked(where/'work.json', pins['work.json']))
    with tarfile.open(root/'cloud-sustain-e1148/inputs.tar.gz', 'r:gz') as archive:
        member = archive.getmember(TABLE)
        require(member.isfile() and member.size == 10_130_424, 'Unexpected training table')
        raw = archive.extractfile(member).read()
    require(sha256(raw).hexdigest() == sustain_registration.TABLE, 'Changed training table')
    data = json.loads(raw)

    def pairs(j):
        return [[data['decks'][i] for i in pair] for pair in data['registrations'][j][:430]]

    require(pairs(0) == spec['pairs'], 'Different deck format')
    # E1300–02 used row 0. Set aside all of row 3 for decisions after training.
    train = pairs(1) + pairs(2)
    field = pairs(3)
    physical = {tuple((deck['identity'], tuple(sorted(deck['cards'].items()))) for deck in pair)
                for pair in pairs(0)+train+field}
    require(len(physical) == 4*430, 'Duplicate matchup')
    Random('E1305/deals').shuffle(train)
    Random('E1305/field').shuffle(field)
    return spec, train, field


def work(spec, pairs, step, *, repeat=False):
    start = N*step
    require(type(step) is int and 0 <= step < BLOCKS and len(pairs[start:start+N]) == N,
            'Wrong block')
    require(type(repeat) is bool, 'Unknown training stream')
    seed = 'E1319' if repeat else 'E1305'
    return dict(spec, seed=f'{seed}/training/{step}', games=N, parallel=N, pairs=pairs[start:start+N])


def minibatches(size, step):
    # Rebalance tail rows instead of giving the last few decisions a whole update.
    require(size >= BATCHES, 'Insufficient decisions for a matched update')
    order = list(range(size))
    rng = Random(f'E1305/batches/{step}')
    for _ in range(2):
        rng.shuffle(order)
        for k in range(BATCHES):
            yield order[k*size//BATCHES:(k+1)*size//BATCHES]


def restrict(net):
    """Plain can only update the common actor and critic. Exclude all other gradients before clipping."""
    net.preference.grad = net.bias.grad = None
    for param in (net.action, net.value, net.offset):
        param.grad[1:].zero_()


def check_plain(net):
    require(all(not bool(x.detach().count_nonzero()) for x in
                (net.preference, net.bias, net.action[1:], net.value[1:], net.offset[1:])),
            'Plan-specific plain update')


def learn(mode, learner, rows, step, *, loss_fn=pilot.objective):
    net, opt = learner
    info = pilot.verify(net, rows)
    stats = []
    for indices in minibatches(len(rows), step):
        b = pilot.batch([rows[i] for i in indices])
        opt.zero_grad(set_to_none=True)
        loss, metrics = loss_fn(net, b)
        require(torch.isfinite(loss), 'Non-finite plan loss')
        loss.backward()
        if mode == 'plain':
            restrict(net)
        norm = torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
        opt.step()
        stats.append([float(metrics[k]) for k in ('kl', 'manager_kl')] + [float(norm)])
    if mode == 'plain':
        check_plain(net)
    require(len(stats) == 2*BATCHES and all(
        row['step'].item() == (step+1)*2*BATCHES for row in opt.state.values()), 'Wrong optimizer age')
    return dict(**info, peak=list(map(max, zip(*stats))), batches=len(stats))


def trace_hash(player):
    # Include policy choices and the unexecuted original code in the reset arm.
    content = [[[int(row[k]) for k in ('turn', 'plan', 'option', 'boundary', 'action')]
                for row in history] for history in player.records]
    return sha256(json.dumps(content, separators=(',', ':')).encode()).hexdigest()


def cpu():
    root = Path('.neural').absolute()
    require(root.resolve(strict=True) == root and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and not torch.cuda.is_available() and os.environ.get('TRACE7_WIRE_LISTS', '0') != '1',
            'CPU only')
    torch.manual_seed(1305)
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    pilot.checked(pilot.source.EXE, pilot.ACTOR)
    return root


def run(mode, *, repeat=False):
    require(mode in (*MODES, 'average', 'grouped'), 'Wrong arm')
    average = mode in ('average', 'grouped')
    if average:
        import option_posterior as conditional
    root = cpu()
    spec, pairs, _ = schedule(root)
    net = list(pilot.policies(root, SLOT))[-1]
    parent = list(pilot.observers(root, SLOT))[-1][1]
    learner = pilot.create()
    dest = root/('plan-learning-e1309-average' if average else f'plan-learning-e1305-{mode}')
    if mode == 'grouped':
        dest = root/'plan-learning-e1311-grouped'
    if repeat:
        require(mode in ('plain', 'hold', 'grouped'), 'Unexpected replication arm')
        dest = root/f'plan-learning-e1319-{mode}'
    loss_fn = pilot.objective
    if average:
        loss_fn = conditional.grouped if mode == 'grouped' else conditional.objective
    dest.mkdir()
    start = perf_counter()
    logs = []
    for step in range(BLOCKS):
        path = dest/f'work-{step}.json'
        pilot.save(path, work(spec, pairs, step, repeat=repeat))
        if average:
            behavior = conditional.fingerprint(learner[0])
        (player,), evidence = pilot.rollout(path, net, {pilot.RESET if mode == 'reset' else 2: learner[0]}, step == 0)
        pilot.checked(pilot.source.EXE, pilot.ACTOR)
        pilot.save(dest/f'accepted-{step}.json', evidence)
        rows, counts = player.credited(evidence['ends'])
        trace = trace_hash(player)
        if average:
            counts['conditional'] = conditional.targets(player, rows, behavior=behavior)
        logs.append(dict(step=step, wins=evidence['wins'], steps=evidence['steps'], **counts, trace=trace,
                         **learn(mode, learner, rows, step, loss_fn=loss_fn)))
        if mode == 'grouped' and step == 0:
            require(not learner[0].preference.count_nonzero() and not learner[0].bias.count_nonzero(),
                    'Spurious early manager gradient')
        learner = pilot.resume(learner)
        with (dest/f'head-{step}.pt').open('xb') as out:
            torch.save(dict(mode=mode, step=step, parent=parent, model=learner[0].state_dict(),
                            optimizer=learner[1].state_dict()), out)
        logs[-1]['elapsed'] = perf_counter()-start
        pilot.save(dest/f'update-{step}.json', logs[-1])
        print(json.dumps(logs[-1], allow_nan=False), flush=True)
    files = {p.name: sha256(p.read_bytes()).hexdigest() for p in dest.iterdir()}
    pilot.save(dest/'report.json', dict(arm=mode, parent=parent, summary=logs, files=files, actor=pilot.ACTOR,
                                       table=sustain_registration.TABLE, torch=str(torch.__version__)))
    print(sha256((dest/'report.json').read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('mode', choices=(*MODES, 'average', 'grouped'), help='E1309 average or E1311 grouped')
    cli.add_argument('--repeat', action='store_true',
                     help='E1319 fresh matched deal, move and plan streams on the same registrations')
    run(**vars(cli.parse_args()))
