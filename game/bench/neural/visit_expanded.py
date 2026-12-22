"""E1254. Check the E1243 checkpoint on a new expanded course at match temperature.

Play one game per paired registration, without a retry or a recipe change
in any running campaign. Preserve the full tapes outside Git for replay.
"""
from argparse import ArgumentParser
from collections import Counter
import os
from pathlib import Path
import shutil
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import expanded_checkpoint as checkpoint
import expanded_course as course
import expanded_duel as duel
import expanded_play as game
from repeat_visits import MIX, VISIT, Visits
from turn_stakes import save

CHILD = 'a7b920b8b76d42a2177e663525aba0ece586a4254c293d63148358501397c9dc'
LABEL = 'expanded-e1254'


def interleave(rounds):
    return [p for each in zip(*rounds,strict=True) for p in each]


def physical(deck):
    return deck['identity'],tuple(sorted(deck['cards'].items()))


def schedule(rounds):
    require(game.hash_json(rounds) == course.COURSE, 'Different E1243 registrations')
    old = interleave(rounds)
    pairs = interleave(course.rotate(old))
    for i,p in enumerate(pairs):
        p['seed'] = f'{LABEL}/{i}'
    for side in ('corp','runner'):
        require(Counter(physical(p[side]) for p in old) == Counter(physical(p[side]) for p in pairs),
                'Changed registration inventory')
    def keys(items):
        return {(physical(r['corp']),physical(r['runner'])) for r in items}
    require(len(keys(pairs)) == 102 and keys(old)&keys(pairs) == keys(old[:2]),
            'An ordinary matchup was reused')
    return pairs


def run(rules, folder, output):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and not os.path.lexists(output), 'CPU and new output required')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1254)
    bun = shutil.which('bun')
    rounds = course.schedule(bun,rules)
    pairs = schedule(rounds)
    require(game.resolve(bun,rules,pairs) == pairs, 'Illegal rotation')
    _,_,parent,opt = checkpoint.load(game.command(bun,rules))
    actor,_ = duel.reload_child(folder,CHILD,parent,opt,rounds)
    visits = Visits()
    output.mkdir()
    print('Locked',game.hash_json(pairs),flush=True)
    ends,choices,_ = game.play(bun,rules,pairs,[(actor,actor)]*len(pairs),
                               label=LABEL,temperature=.6,visits=visits)
    tape = save(output/'games.json',dict(pairs=pairs,ends=ends,choices=choices))
    summary = visits.summary()
    report = dict(rules=game.RULES, course=game.hash_json(pairs), child=CHILD, label=LABEL,
                  temperature=.6, mix=MIX, visit=VISIT, tape=tape, audit=game.hash_json(ends),
                  games=len(ends), steps=sum(e['steps'] for e in ends),
                  longest=max(e['steps'] for e in ends), observations=sum(map(len,choices)),
                  eligible=summary, games_eligible=len({row[0] for row in summary}))
    print('Verified',save(output/'report.json',report),flush=True)


if __name__ == '__main__':
    cli=ArgumentParser(description=__doc__)
    cli.add_argument('rules',type=Path)
    cli.add_argument('folder',type=Path)
    cli.add_argument('output',type=Path)
    run(**vars(cli.parse_args()))
