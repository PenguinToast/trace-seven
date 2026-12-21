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
from catalog_replay import Driver, manual_features, require, script, SEATS, source, tables


DECKS = '25fa3f3002486acaa1631d9829dc0edf6555dfafb70b47b9c208b6f95c36829d'
VANILLA_DECKS = 'd7eb0d239af8896db19b0da59bf7f10db8569e82bbca6a90b6262da45f02cfff'


REBOOT_DECKS = '66780ca41e5185b93668a019d4af1db04c4e7f3afa8621a308f425c3ab0fcd97'


def workload(raw, prefix, *, vanilla=False, reboot=False):
    require(not (vanilla and reboot), 'Choose a single legal fixture')
    require(re.fullmatch(r'[!-~][ -~]*', prefix), 'Invalid replay seed prefix')
    require(sha256(raw).hexdigest() == (REBOOT_DECKS if reboot else VANILLA_DECKS if vanilla else DECKS), 'Changed legal registrations')
    spec = json.loads(raw)
    require(spec['games'] == len(spec['pairs']) == (15 if vanilla or reboot else 12), 'Unexpected registration count')
    return dict(spec, parallel=spec['games'])


def verify(expected, oracle, traces, *, vanilla=False, reboot=False):
    require(len(expected) == len(traces) == (15 if vanilla or reboot else 12) and set(oracle) == {'checked'}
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


def run(exe, game, bun, prefix='e1182', *, vanilla=False, reboot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    spec = workload(source(bun, game, '--decks', vanilla, reboot), prefix, vanilla=vanilla, reboot=reboot)
    torch.set_num_threads(1)
    base = [bun, '--no-env-file', '--no-install']
    game = game.resolve(strict=True)
    doc, parent, net, opt = transfer.load([*base, HERE/'offline/expanded_catalog.ts', game])
    count = spec['games']
    seeds = [f'{prefix}/{i}' for i in range(count)]
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        files = tables(bun, game, path, vanilla, reboot)
        (path/'seeds.json').write_text(json.dumps(seeds))
        (path/'workload.json').write_text(json.dumps(spec, allow_nan=False))
        cmd = [exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files]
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
        oracle = json.loads(subprocess.check_output([*base, script(vanilla, reboot), game,
                                                     '--audit', tape], timeout=180))
        verify(expected, oracle, choices, vanilla=vanilla, reboot=reboot)
    trainees = []
    for i, result in enumerate(expected):
        for side in SEATS:
            rows = histories[i, side]
            require(rows, 'Missing seat')
            rows[-1][0][3] = 1 if result['winner'] == side else -1
            trainees.append(rows)
    formats = ('historical','reboot') if reboot else ('historical',)
    stats = transfer.train_sample(doc, parent, net, opt, expected, trainees, formats=formats)
    registered = {k for decks in spec['pairs'] for deck in decks for k in (deck['identity'], *deck['cards'])}
    for edition in formats:
        designs = len(registered.intersection(doc[edition]))
        require(designs > 0 and stats['designs'][edition] == dict(observed=designs, updated=designs),
                'Missing registered '+edition+' design gradients')
    return dict(stats, parent=transfer.PARENT, prefix=prefix, steps=sum(g['steps'] for g in expected),
                passes=sum(g['passes'] for g in expected), actor_rows=sum(map(len, choices)),
                audit=sha256(json.dumps(expected, sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('game', type=Path)
    parser.add_argument('--bun', default='bun')
    parser.add_argument('--prefix')
    parser.add_argument('--vanilla', action='store_true', help='Use E1185 legal fixtures')
    parser.add_argument('--reboot', action='store_true', help='Use the E1190 legal Reboot fixtures')
    args = parser.parse_args()
    prefix = args.prefix if args.prefix is not None else ('e1190' if args.reboot else 'e1185' if args.vanilla else 'e1182')
    result = run(args.exe.resolve(strict=True), args.game, args.bun, prefix, vanilla=args.vanilla, reboot=args.reboot)
    print(json.dumps(result, sort_keys=True,
                     allow_nan=False))
