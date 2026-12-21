"""E1182. Fresh expanded-list Rust self-play under a full independent TS replay.

Use the operator CPU interpreter with CUDA hidden. Execute a disposable
two-pass update only if every game, observation and selected action agrees.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_transfer as transfer
from catalog_replay import CATALOG, Driver, manual_features, require, SEATS, source


DECKS = '25fa3f3002486acaa1631d9829dc0edf6555dfafb70b47b9c208b6f95c36829d'


def workload(raw, prefix):
    require(re.fullmatch(r'[!-~][ -~]*', prefix), 'Invalid replay seed prefix')
    require(sha256(raw).hexdigest() == DECKS, 'Changed legal registrations')
    return dict(json.loads(raw), parallel=12)


def verify(expected, oracle, traces):
    require(len(expected) == len(traces) == 12 and set(oracle) == {'checked'}
            and oracle['checked'] == expected, 'Unverified expanded-list match')
    for i, (game, picks) in enumerate(zip(expected, traces, strict=True)):
        require(game['deal'] == i and game['winner'] in SEATS and len(picks) > 0
                and game['steps'] == game['passes'] + len(picks), 'Unfinished or reordered match')


@torch.inference_mode()
def sample(proc, spec, seeds, net):
    net.eval()
    jobs = [dict(index=i, corp='net', runner='net') for i in range(len(seeds))]
    slots = [(i, s) for i in range(len(seeds)) for s in SEATS]
    memory = {k: torch.zeros(net.width) for k in slots}
    rng = {k: random.Random(json.dumps([seeds[k[0]], k[1]])) for k in slots}
    histories = {k: [] for k in slots}
    driver = Driver(proc, jobs, spec['parallel'], True, shadow=True, **manual_features(spec))
    completed = {}
    while driver.remaining[0]:
        frame = driver.receive(0)
        for end in frame['results']:
            i = end['i']
            require(i not in completed and end['winner'] in SEATS, f'Unfinished native game {i}: {end}')
            completed[i] = dict(deal=i, winner=end['winner'], steps=end['steps'],
                                passes=end['forced_passes'], digest=driver.hashes[i].hexdigest())
        if not frame['batch']:
            continue
        keys = [(r['i'], r['side']) for r in frame['batch']]
        rows = [np.frombuffer(r['row'], dtype='<i2').copy() for r in frame['batch']]
        x = transfer.model.batch_rows(rows, net.device, net.spec)
        h = torch.stack([memory[k] for k in keys])
        logits, values, _, after = net(*x, h, compute_belief=False)
        require(torch.isfinite(values).all() and torch.isfinite(after).all(), 'Nonfinite estimate or memory')
        actions = []
        for j, (key, row) in enumerate(zip(keys, rows, strict=True)):
            # Never sample from a padded action. Preserve each seat's previous
            # recurrent input and pre-update log probability for behavior replay.
            logp = logits[j, :int(row[1])].float().log_softmax(0)
            require(torch.isfinite(logp).all(), 'Nonfinite score')
            prob = logp.exp().numpy()
            draw = rng[key].getrandbits(24)*2.**-24
            choice = min(len(prob)-1, int((prob.cumsum() <= draw).sum()))
            row[2] = choice
            histories[key].append((row, float(logp[choice]), float(values[j].item()), h[j].numpy().copy()))
            memory[key] = after[j].clone()
            actions.append(choice)
        driver.send(0, actions)
    return [completed[i] for i in range(len(jobs))], driver.trace, histories


def run(exe, game, bun, prefix='e1182'):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    spec = workload(source(bun, game, '--decks'), prefix)
    torch.set_num_threads(1)
    base = [bun, '--no-env-file', '--no-install']
    game = game.resolve(strict=True)
    doc, parent, net, opt = transfer.load([*base, HERE/'offline/expanded_catalog.ts', game])
    catalog = source(bun, game, '--catalog')
    require(sha256(catalog).hexdigest() == CATALOG, 'Unregistered catalogue')
    seeds = [f'{prefix}/{i}' for i in range(12)]
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path/'cards.json').write_bytes(catalog)
        (path/'seeds.json').write_text(json.dumps(seeds))
        (path/'workload.json').write_text(json.dumps(spec, allow_nan=False))
        cmd = [exe, 'catalog-replay', path/'workload.json', path/'seeds.json', path/'cards.json']
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              env=dict(os.environ, TRACE7_POLICY_THREADS='2')) as proc:
            try:
                expected, choices, histories = sample(proc, spec, seeds, net)
                proc.stdin.close()
                require(proc.wait(timeout=10) == 0 and not proc.stdout.read(), 'Incomplete Rust shutdown')
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
        tape = path/'tape.json'
        tape.write_text(json.dumps(dict(seeds=seeds, choices=choices)))
        oracle = json.loads(subprocess.check_output([*base, HERE/'offline/catalog_subset.ts', game,
                                                     '--audit', tape], timeout=180))
        verify(expected, oracle, choices)
    trainees = []
    for i, result in enumerate(expected):
        for side in SEATS:
            rows = histories[i, side]
            require(rows, 'Missing seat')
            rows[-1][0][3] = 1 if result['winner'] == side else -1
            trainees.append(rows)
    stats = transfer.train_sample(doc, parent, net, opt, expected, trainees, formats=('historical',))
    require(stats['designs']['historical'] == dict(observed=12, updated=12), 'Missing breaker gradients')
    return dict(stats, parent=transfer.PARENT, prefix=prefix, steps=sum(g['steps'] for g in expected),
                passes=sum(g['passes'] for g in expected), actor_rows=sum(map(len, choices)),
                audit=sha256(json.dumps(expected, sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('game', type=Path)
    parser.add_argument('--bun', default='bun')
    parser.add_argument('--prefix', default='e1182')
    args = parser.parse_args()
    print(json.dumps(run(args.exe.resolve(strict=True), args.game, args.bun, args.prefix), sort_keys=True,
                     allow_nan=False))
