"""E1292. Play the E1254 workload afresh on the verified E1291 successor.

Run catalog_refresh.py NEW_OUTPUT with CUDA hidden, from operator game/.
Never supply a decision from one game version to the policy on the other.
"""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_drift import NEW, OLD, EXPECTED, TAPE, stage, sha256
from checkpoint_window import regular, require
from span_window import _bind
import visit_expanded as trial
from visit_expanded import game, course, checkpoint, duel
from turn_stakes import save


def current(root):
    files = {p.relative_to(root).as_posix():sha256(regular(p).read_bytes()).hexdigest()
             for p in root.rglob('*') if p.is_file()}
    require((len(files),game.hash_json(files)) == EXPECTED[NEW], 'Changed E1291 engine')


def run(output):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and not os.path.lexists(output), 'CPU and absent directory required')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1254)
    bun = shutil.which('bun')
    origin = Path('.neural/expanded-e1243').absolute()
    old = origin/'rules'
    game.check_rules(old)
    historical = regular(Path('.neural/visit-expanded-e1254/games.json').absolute()).read_bytes()
    require(sha256(historical).hexdigest() == TAPE, 'Changed comparison')
    original = json.loads(historical)
    rounds = course.schedule(bun, old)
    pairs = trial.schedule(rounds)
    require(pairs == original['pairs'], 'Expected the same 102 games')
    with TemporaryDirectory() as tmp:
        latest = Path(tmp).resolve()/NEW
        require(stage(latest,NEW) == EXPECTED[NEW], 'Unexpected source')
        require(game.resolve(bun,latest,pairs) == pairs, 'Invalid registration')
        doc,_,parent,opt = checkpoint.load(game.command(bun, old))
        new,_,net,_ = checkpoint.load(game.command(bun, latest))
        require(doc['cards'] == new['cards'] and net.spec == parent.spec and torch.equal(net.prints,parent.prints),
                'Changed network vocabulary or features')
        actor,_ = duel.reload_child(origin/'training-b/round-1',trial.CHILD,parent,opt,rounds)
        print('Verified checkpoint and expanded vocabulary',flush=True)
        visits = trial.Visits()
        play = _bind(game.play,check_rules=current)
        ends,choices,_ = play(bun, latest, pairs, [(actor,actor)]*len(pairs), label=trial.LABEL,
                              temperature=.6, visits=visits)
        game.check_rules(old)
    output.mkdir()
    tape = save(output/'games.json',dict(pairs=pairs,ends=ends,choices=choices))
    summary = visits.summary()
    changes = {k:[i for i,(a,b) in enumerate(zip(original['ends'],ends,strict=True)) if a[k]!=b[k]]
               for k in ('winner','digest','steps','passes')}
    changes['indices'] = [i for i,(a,b) in enumerate(zip(original['choices'],choices,strict=True)) if a!=b]
    report = dict(old=OLD, current=NEW, rules=EXPECTED[NEW], parent_tape=TAPE,
                  course=game.hash_json(pairs), child=trial.CHILD, label=trial.LABEL, temperature=.6,
                  mix=trial.MIX, visit=trial.VISIT, tape=tape, audit=game.hash_json(ends),
                  games=len(ends), steps=sum(e['steps'] for e in ends), changes=changes,
                  longest=max(e['steps'] for e in ends), observations=sum(map(len,choices)),
                  eligible=summary, games_eligible=len({r[0] for r in summary}))
    print('Verified',save(output/'report.json',report),flush=True)
    return report


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('output',type=Path)
    print(json.dumps(run(**vars(cli.parse_args()))))
