"""E1243. Two successive, auditable updates spanning all registerable prints."""
import argparse
from collections import Counter
from contextlib import redirect_stdout
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_batch as batch
import catalog_transfer as transfer
import expanded_checkpoint as checkpoint
import expanded_play as game
from checkpoint_window import regular, require


def rotate(pairs):
    """Permute opponents within each edition, keeping identity coverage and the two lessons."""
    groups = {}
    for i, pair in enumerate(pairs):
        require(pair['corp']['format'] == pair['runner']['format'], 'Inconsistent edition')
        if i >= 2:
            groups.setdefault(pair['corp']['format'], []).append(i)
    require(sorted(map(len, groups.values())) == [26, 74], 'Wrong format counts')
    rounds = [[], []]
    for i, pair in enumerate(pairs):
        r = i % 2
        group = groups.get(pair['corp']['format']) if i >= 2 else None
        j = group[(group.index(i)+1) % len(group)] if group else i
        rounds[r].append(dict(corp=pair['corp'], runner=pairs[j]['runner'],
                              seed=f'expanded-e1243-{r}/{len(rounds[r])}'))
    return rounds


def schedule(bun, rules):
    game.check_rules(rules)
    raw = json.loads(subprocess.check_output([*game.command(bun, rules, 'catalog_coverage'), '--pairs'],
                                             timeout=120))
    original = raw['pairs']
    require(len(original) == 102 and raw['summary']['hash'] == batch.PIN and
            transfer.sha256(json.dumps(original, separators=(',', ':'), ensure_ascii=False).encode()).hexdigest()
            == batch.PIN, 'Unexpected coverage')
    rounds = rotate(original)
    require(all(len(pairs) == 51 and game.resolve(bun, rules, pairs) == pairs for pairs in rounds),
            'Illegal rotation')
    for side in batch.SIDES:
        require(Counter(game.hash_json(p[side]) for p in original) ==
                Counter(game.hash_json(p[side]) for pairs in rounds for p in pairs), 'Lost registration')
    require(game.hash_json(rounds) == COURSE, 'Changed pair assignments')
    return rounds


COURSE = '596e4482c20bb0c6ee0417f9d1ca1c2816b8efe01bf2f6fa692b605719dcdac5'
SEEDS = (1243001, 1243002)


def metadata(rounds, i, previous):
    require(game.hash_json(rounds) == COURSE and i in (0, 1) and (previous is None) == (i == 0),
            'Wrong coverage or checkpoint interval')
    return dict(round=i, seed=SEEDS[i], parent=checkpoint.PARENT, previous=previous,
                course=COURSE, schedule=game.hash_json(rounds[i]), rules=game.RULES,
                retry=31 if i == 0 else None,  # original deal 31 exceeded the 24k action cap
                vocabulary=transfer.EXTENSION, teacher_free=True, entropy=.003, passes=2)


def resume(root, pin, net, opt, rounds, i, previous):
    folder = root/f'round-{i}'
    receipt = checkpoint.restore(folder, pin, net, opt)
    require(all(receipt.get(k) == v for k,v in metadata(rounds, i, previous).items()), 'Changed round')
    proof = json.loads(regular(folder/'games.json').read_bytes())
    require(game.hash_json(proof) == receipt['tape'] and game.hash_json(proof['ends']) == receipt['audit']
            and proof['pairs'] == rounds[i] and len(proof['choices']) == len(proof['ends']) == 51,
            'Changed trajectory receipt')
    return receipt


def run_round(root, bun, rules, rounds, i, previous):
    record = metadata(rounds, i, previous)
    rng = record['seed']
    random.seed(rng)
    np.random.seed(rng)
    torch.manual_seed(rng)
    doc, parent, net, opt = checkpoint.load(game.command(bun, rules))
    if previous is not None:
        resume(root, previous, net, opt, rounds, 0, None)
    require(opt.param_groups[0]['lr'] == .000003, 'Changed learning rate')
    folder = root/f'round-{i}'
    folder.mkdir()
    pairs = rounds[i]
    started = perf_counter()
    print('Collecting', i, record['schedule'], flush=True)
    ends, choices, histories = game.play(bun, rules, pairs, [(net, net)]*len(pairs),
                                        label=f'expanded-e1243-{rng}', retry=record['retry'])
    elapsed = perf_counter()-started
    # play returns only after the independent reference has checked every
    # frame. Persist the literal tape before assigning terminal signs.
    proof = dict(pairs=pairs, ends=ends, choices=choices)
    game.store(folder/'games.json', proof)
    rows = batch.authorize(ends, dict(checked=ends), choices, histories)
    before = net.design.weight.detach().clone()
    print('Training', i, len(rows), 'seats after', round(elapsed, 2), 'seconds', flush=True)
    with redirect_stdout(sys.stderr):
        stats = transfer.train_sample(doc, parent, net, opt, ends, rows, formats=('historical','reboot'),
                                      seed=rng, entropy=record['entropy'])
    stats.pop('games')
    info = {k:j for j, k in enumerate(net.spec['cardIds'], 1)}
    added = {info[k] for p in pairs for side in batch.SIDES
             for k in (p[side]['identity'], *p[side]['cards']) if info[k] > transfer.ORIGINAL}
    moved = set(torch.nonzero((before != net.design.weight.detach()).any(dim=1)).flatten().tolist())
    require(added <= moved, 'A registered design failed to update')
    record.update(stats, games=len(ends), tape=game.hash_json(proof), audit=game.hash_json(ends),
                  new_registered=len(added), new_moved=len(added & moved), steps=sum(e['steps'] for e in ends),
                  passes_skipped=sum(e['passes'] for e in ends), rollout_and_audit_s=elapsed,
                  train_s=perf_counter()-started-elapsed)
    record = json.loads(json.dumps(record, sort_keys=True, allow_nan=False))
    game.check_rules(rules)
    pin = checkpoint.publish(folder, net, opt, record)
    print('Published', i, pin, record['adam'], flush=True)
    _, _, copy, optimizer = checkpoint.load(game.command(bun, rules))
    require(resume(root, pin, copy, optimizer, rounds, i, previous) == record, 'Roundtrip changed')
    game.store(folder/'verified.json', dict(sha256=pin, receipt=record))
    print('Restored', i, pin, flush=True)
    return pin


def run(root, bun, rules, previous):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    rounds = schedule(bun, rules)
    metadata(rounds, 0, None)
    root = root.absolute()
    require(root.resolve() == root and root.parent.resolve(strict=True) == root.parent, 'Unsafe output')
    if previous is None:
        root.mkdir()
        previous = run_round(root, bun, rules, rounds, 0, None)
    else:
        require(json.loads(regular(root/'round-0/verified.json').read_bytes())['sha256'] == previous,
                'Expected the verified midpoint')
    current = run_round(root, bun, rules, rounds, 1, previous)
    print('Completed', COURSE, previous, current, flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('rules', type=Path)
    cli.add_argument('root', type=Path)
    cli.add_argument('--bun', default=shutil.which('bun'))
    cli.add_argument('--previous', help='Resume at round 1 using an exact verified round 0 digest')
    run(**vars(cli.parse_args()))
