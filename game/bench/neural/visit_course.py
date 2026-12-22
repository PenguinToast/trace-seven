"""E1251. Replay the original expanded course's capped opening without a reroll.

CPU operator only. No changes to the course, evaluator or any saved weights.
The published E1243 first round has different draws only for deal 31.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import shutil
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_batch as batch
import catalog_transfer as transfer
from checkpoint_window import regular, require
import expanded_checkpoint as checkpoint
import expanded_course as course
import expanded_play as game
from repeat_visits import Visits, VISIT, MIX


ROUND = '540ff0a92c43c5f4426375dec8ba64db7314f16cc57219c68bbc90800a5988e5'
INDEX = 31


def run(rules, reference, output):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    require(not os.path.lexists(output), 'Existing experiment')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    seed = course.SEEDS[0]
    random.seed(seed)
    np.random.seed(seed)
    torch.manual_seed(seed)
    bun = shutil.which('bun')
    pairs = course.schedule(bun, rules)[0]
    base = json.loads(regular(reference/'round-0'/'games.json').read_bytes())
    require(game.hash_json(base) == ROUND and base['pairs'] == pairs
            and len(pairs) == 51 and VISIT == 4 and MIX == .25, 'Changed comparison')
    doc, parent, net, opt = checkpoint.load(game.command(bun, rules))
    clock = Visits()
    started = perf_counter()
    output.mkdir()
    ends, choices, histories = game.play(bun, rules, pairs, [(net,net)]*len(pairs),
                                        label=f'expanded-e1243-{seed}', visits=clock)
    elapsed = perf_counter()-started
    proof = dict(pairs=pairs, ends=ends, choices=choices)
    game.store(output/'games.json', proof)
    exact = [i for i in range(len(pairs)) if i != INDEX and
             ends[i] == base['ends'][i] and choices[i] == base['choices'][i]]
    changed = sorted(set(range(51)) - set(exact) - {INDEX})
    summary = clock.summary()
    print('Verified',len(exact),'of 50 other tapes identical. Changed',changed,flush=True)
    print('Repeated seats',summary,flush=True)
    require(any(i == INDEX and s == 'corp' and n for i,s,_,n,_ in summary), 'Missed the known cycle')
    rows = batch.authorize(ends,dict(checked=ends),choices,histories)
    stats = transfer.train_sample(doc,parent,net,opt,ends,rows,formats=('historical','reboot'),
                                  seed=seed,entropy=.003,visits=clock)
    stats.pop('games')
    require(clock.replayed is not None and len(clock.replayed) == 2*len(ends), 'Missing PPO verification')
    result = dict(teacher_free=True, parent=checkpoint.PARENT, rules=game.RULES, course=course.COURSE,
                  mix=MIX, visit=VISIT, seed=seed, reference=ROUND, application=summary,
                  changed_others=changed, original=ends[INDEX], tape=game.hash_json(proof),
                  audit=game.hash_json(ends), rollout_audit_s=elapsed, seconds=perf_counter()-started, **stats)
    game.store(output/'report.json',result)
    print('Verified report',sha256(regular(output/'report.json').read_bytes()).hexdigest(),flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('rules',type=Path)
    cli.add_argument('reference',type=Path)
    cli.add_argument('output',type=Path)
    run(**vars(cli.parse_args()))
