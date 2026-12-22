"""E1512. Find the first late event offer per game from the verified E1508 baseline.

Use turn_offer.py --collect DRAW in E1503's CPU environment. --read DRAW
validates a saved observation without starting a second replay. Full-engine
replay reads both lists but the detector gets only Runner views.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0,str(HERE))
import turn_widen as baseline
from turn_widen import _claim, game, regular, require, save, study, wide


ROOT = Path('.neural/turn-offer-e1512')


def source(bun, root, draw):
    label, pairs = study.schedule(bun, root, draw)
    key = baseline.session(bun,pairs,label)
    doc = json.loads(regular(baseline.ROOT/f'{draw}.json').read_bytes())
    tape = doc['tape']
    require(doc['key']==key and doc['pin']==game.hash_json([key,tape])
            and tape['pairs']==pairs and len(pairs)==len(tape['ends'])==len(tape['choices'])==102,
            'Changed baseline')
    return label, tape, doc['pin']


def observe(bun,root,tape):
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'tape.json'
        game.store(path,{k:tape[k] for k in ('pairs','ends','choices')})
        report = json.loads(subprocess.check_output(
            [*game.command(bun,root,'turn_offer'),path],timeout=1800))
    wide.field.current(root)
    return report['offers']


def code(path):
    return sha256(regular(HERE/path).read_bytes().replace(b'\r\n', b'\n')).hexdigest()


def targets(bun,root,draw,read):
    label, tape, pin = source(bun,root,draw)
    key = [pin,code('offline/turn_offer.ts'),code('offline/turn_discovery.ts'),code('turn_offer.py')]
    path = ROOT/str(draw)/'offers.json'
    if not path.exists():
        require(not read, 'Missing offer receipt')
        offers = observe(bun,root,tape)
        save(path,dict(key=key,offers=offers,digest=game.hash_json([key,offers])),exclusive=True)
    doc = json.loads(regular(path).read_bytes())
    offers = doc['offers']
    require(doc['key']==key and doc['digest']==game.hash_json([key,offers]) and len(offers)==102,
            'Wrong observer')
    for k, row in enumerate(offers):
        if row is None:
            continue
        opts = row['actions']
        require(0<=row['index']<len(tape['choices'][k]) and row['menu']>=3 and row['turn']>=1
                and opts and sorted(set(opts))==opts and all(type(j) is int and j>=0 for j in opts),
                'Incorrect offer position')
    return label,tape,offers,doc['digest']


def changed(tape,offers):
    return [k for k,row in enumerate(offers)
            if row is not None and tape['choices'][k][row['index']] not in row['actions']]


def setup(draw,read,operation):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available()
            and draw in range(study.DRAWS), 'CPU operator only')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1503)
    torch.set_num_threads(2)
    bun = shutil.which('bun')
    field = wide.field
    dest = ROOT/str(draw)
    if not read:
        dest.mkdir(parents=True,exist_ok=True)
    require(dest.resolve(strict=True)==dest.absolute(),'Linked output')
    with TemporaryDirectory() as tmp, _claim(dest):
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root,field.NEW)==field.EXPECTED[field.NEW],'Changed release')
        return operation(bun,root,draw,read)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--collect', action='store_true')
    mode.add_argument('--read', action='store_true')
    cli.add_argument('draw',type=int)
    args = cli.parse_args()
    _, tape, offers, pin = setup(args.draw,args.read,targets)
    print(args.draw,pin,sum(x is not None for x in offers),len(changed(tape,offers)))
