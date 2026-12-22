"""E1227. Check learning across the legal current catalogue, CPU only.

From the operator game directory run catalog_batch.py MAIN_GAME with
Bun on PATH and CUDA hidden. Weights and optimizer stay in memory.
"""
from argparse import ArgumentParser
from collections import Counter
from contextlib import redirect_stdout
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _sample
import catalog_transfer as transfer
from dual_report import require
from wire import words

PIN = '786529f64c8129d9dd8ae6819acfbecb50cc9d99b8058c14bfd1aa36dcb616a8'
SIDES = ('corp', 'runner')


def lists(pair, ids):
    return tuple((ids[k], z, d['cards'][k]) for z, side in enumerate(SIDES, 1)
                 for d in [pair[side]] for k in sorted(d['cards']))


def schedule(payload, ids):
    pairs = payload['pairs']
    registered = set()
    raw = json.dumps(pairs, separators=(',', ':'), ensure_ascii=False).encode()
    require(sha256(raw).hexdigest() == PIN == payload['summary']['hash'] and len(pairs) == 102,
            'Unpinned coverage schedule')
    for i, p in enumerate(pairs):
        require(p['seed'] == f'cover-e1227/{i}' and p['corp']['format'] == p['runner']['format'],
                'Changed deal or edition')
        for side in SIDES:
            registered.update([p[side]['identity'], *p[side]['cards']])
    require(len(registered) == 2637 and sorted(set(ids)-registered) == sorted(payload['summary']['omitted']),
            'Changed physical coverage')
    return pairs, {ids[k] for k in registered}


def frame(packet, expected, ids, first):
    side = packet['side']
    row, registered = transfer.decode(dict(side=side, row=words(packet['row'])), len(ids))
    require(registered == expected[0], 'Changed player or opponent list')
    if first:
        board = row[52:52+32*int(row[0])].reshape(-1,32)
        for z, name in enumerate(SIDES, 3):
            require(board[board[:,1] == z,0].tolist() == [ids[expected[1][name]['identity']]],
                    'Changed starting identity')
    return row


def dispatch(seats, rows, memory, rng, policies, temperature, visits=None):
    """Only matched CPU simulations. Group by network and restore original game order."""
    require(0 < temperature <= 1 and len(rows) == len(seats) == len(set(seats)), 'Invalid batch')
    groups = {}
    for j, (i, side) in enumerate(seats):
        net = policies[i][SIDES.index(side)]
        groups.setdefault(net, []).append(j)
    output = [None]*len(rows)
    for net, indices in groups.items():
        keys = [seats[j] for j in indices]
        selected = [rows[j] for j in indices]
        h = torch.stack([memory[k] for k in keys])
        logits, values, _, after = net(*transfer.model.batch_rows(selected, net.device, net.spec),
                                       h, compute_belief=False)
        scores = logits/temperature
        if visits is not None:
            from repeat_visits import widen
            scores = widen(scores, [visits.observe(k,r) for k,r in zip(keys,selected,strict=True)])
        scores = scores.log_softmax(-1).numpy()
        require(scores.ndim == 2 and scores.shape[0] == len(selected)
                and all(0 < r[1] <= scores.shape[1] for r in selected)
                and torch.isfinite(values).all() and torch.isfinite(after).all()
                and np.array_equal(np.isfinite(scores), np.arange(scores.shape[1]) <
                                   np.array([r[1] for r in selected])[:,None]), 'Bad output')
        actions = _sample(scores, keys, rng)
        for local, (j, a) in enumerate(zip(indices, actions, strict=True)):
            require(0 <= a < rows[j][1], 'Out-of-range move')
            output[j] = (a, float(scores[local,a]), float(values[local]), after[local].clone())
    return output


def streams(keys, label, retry):
    """Resample both seat streams for one declared incomplete game only."""
    require(retry is None or (type(retry) is int and all((retry,s) in keys for s in SIDES)),
            'Invalid incomplete game')
    return {k:random.Random(json.dumps([label if k[0] != retry else label+'/retry1', *k]))
            for k in keys}


@torch.inference_mode()
def collect(proc, pairs, ids, net, *, policies=None, label='e1227', temperature=1., retry=None, visits=None):
    if policies is None:
        policies = [(net, net)]*len(pairs)
    require(len(policies) == len(pairs) and all(len(p) == 2 for p in policies), 'Missing seat policy')
    for actor in {n for pair in policies for n in pair}:
        require(actor.device.type == 'cpu' and actor.spec == net.spec and actor.width == net.width,
                'Changed observation schema')
        actor.eval()
    keys = [(i,s) for i in range(len(pairs)) for s in SIDES]
    memory = {k:torch.zeros(net.width) for k in keys}
    rng = streams(keys, label, retry)
    histories = {k:[] for k in keys}
    registered = [(lists(p, ids), p) for p in pairs]
    choices = [[] for p in pairs]
    traces = [sha256() for p in pairs]
    finished = {}
    active = list(range(len(pairs)))
    tick = 0
    started = perf_counter()
    while active:
        data = proc.stdout.readline()
        require(data, 'Premature TS exit')
        event = json.loads(data)
        for e in event['results']:
            i = e['deal']
            require(i in active and e['winner'] in SIDES and len(choices[i])+e['passes'] == e['steps']
                    and 0 < e['steps'] <= 24000, 'Incomplete result')
            finished[i] = dict(**e, digest=traces[i].hexdigest())
            active.remove(i)
        batch = event['batch']
        require([f['i'] for f in batch] == active, 'Lost or reordered game')
        if not active:
            break
        seats = [(f['i'], f['side']) for f in batch]
        rows = [frame(f, registered[k[0]], ids, not histories[k]) for f,k in zip(batch,seats,strict=True)]
        replies = dispatch(seats, rows, memory, rng, policies, temperature, visits)
        actions = [r[0] for r in replies]
        for k, row, (a, score, value, after) in zip(seats, rows, replies, strict=True):
            i = k[0]
            require(0 <= a < row[1], 'Out-of-range move')
            choices[i].append(a)
            traces[i].update(row.nbytes.to_bytes(4,'little'))
            traces[i].update(row)
            traces[i].update(a.to_bytes(4,'little'))
            row[2] = a
            histories[k].append((row, score, value, memory[k].numpy().copy()))
            memory[k] = after
        proc.stdin.write(json.dumps(actions).encode()+b'\n')
        proc.stdin.flush()
        tick += 1
        if tick % 100 == 0:
            print('Frames',tick,'active',len(active),'seconds',round(perf_counter()-started,2),
                  file=sys.stderr,flush=True)
    return [finished[i] for i in range(len(pairs))], choices, histories


def authorize(expected, audit, choices, histories):
    require(set(audit) == {'checked'} and audit['checked'] == expected and
            len(expected) == len(choices) > 0 and len(histories) == len(expected)*2, 'Unverified game')
    trainees = []
    for i, (end, tape) in enumerate(zip(expected, choices, strict=True)):
        require(end['deal'] == i and end['winner'] in SIDES and len(tape) == end['steps']-end['passes']
                == sum(len(histories[i,s]) for s in SIDES), 'Incomplete trace')
        for side in SIDES:
            rows = histories[i,side]
            require(rows and all(r[0][3] == 0 for r in rows), 'Missing or already labeled history')
            trainees.append(rows)
    for j, rows in enumerate(trainees):
        rows[-1][0][3] = 1 if expected[j//2]['winner'] == SIDES[j%2] else -1
    return trainees


def run(game, bun):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1227)
    base = [bun, '--no-env-file', '--no-install']
    game = game.resolve(strict=True)
    cmd = [*base, HERE/'offline/catalog_batch.ts', game]
    doc, parent, net, opt = transfer.load([*base, HERE/'offline/expanded_catalog.ts', game])
    ids = {name:i for i,name in enumerate(net.spec['cardIds'],1)}
    raw = subprocess.check_output([*base, HERE/'offline/catalog_coverage.ts', game, '--pairs'])
    pairs, target = schedule(json.loads(raw), ids)
    with subprocess.Popen([*cmd,'--play'], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        try:
            expected, choices, histories = collect(proc,pairs,ids,net)
            proc.stdin.close()
            require(proc.wait(timeout=30) == 0 and not proc.stdout.read(), 'Unexpected worker exit')
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    with TemporaryDirectory() as folder:
        tape = Path(folder)/'replay.json'
        tape.write_text(json.dumps(dict(seeds=[p['seed'] for p in pairs], choices=choices)), encoding='utf8')
        audit = json.loads(subprocess.check_output([*cmd, '--audit', tape], timeout=1200))
    trainees = authorize(expected, audit, choices, histories)
    print('Verified',len(expected),'games',sum(map(len,trainees)),'rows',file=sys.stderr,flush=True)
    before = net.design.weight.detach().clone()
    stats = transfer.train_sample(doc, parent, net, opt, expected, trainees, formats=('historical','reboot'))
    changed = set((net.design.weight.detach() != before).any(dim=1).nonzero().flatten().tolist())
    extras = {i for i in target if i > transfer.ORIGINAL}
    require(extras <= changed, 'Registered new prints did not all receive updates')
    return dict(stats, registered=len(target), added=len(extras), updated_extra=len(changed & extras),
                parent=transfer.PARENT, vocabulary=transfer.EXTENSION, schedule=PIN,
                steps=sum(e['steps'] for e in expected), passes=sum(e['passes'] for e in expected),
                formats=Counter(p['corp']['format'] for p in pairs),
                rows=sum(map(len,trainees)), audit=sha256(json.dumps(expected,sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('game', type=Path)
    parser.add_argument('--bun', default=shutil.which('bun'))
    args = parser.parse_args()
    # The shared PPO loop emits batch progress on long rehearsals.
    with redirect_stdout(sys.stderr):
        result = run(**vars(args))
    print(json.dumps(result, sort_keys=True, allow_nan=False))
