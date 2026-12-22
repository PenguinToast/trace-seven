"""E1508. Does a second visible repetition clock actually change long games?

Run turn_widen.py --run on the E1503 operator. Use --read to
verify the resulting files without starting any new simulation. This is a
frozen diagnostic. The changed logits are never used for learning.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_cycles import Diagnostic
from turn_discovery import _bind, _claim, game, regular, require, wide
import turn_discovery as study
from peer_follow import save


ROOT = Path('.neural/turn-widen-e1508')


class Clock(Diagnostic):
    def __init__(self, pairs):
        super().__init__(True)
        self.rows = [dict(first=None, count=0, decisions=0) for _ in pairs]

    def observe(self, seat, row):
        item = self.rows[seat[0]]
        n = len(self.extra)
        result = super().observe(seat, row)
        if len(self.extra) > n:
            if item['first'] is None:
                item['first'] = item['decisions']
            item['count'] += 1
        item['decisions'] += 1
        return result


def session(bun, pairs, label):
    key = study.session(bun,'clean',label,pairs)
    files = ('turn_widen.py','catalog_cycles.py')
    return dict(key, widen=game.hash_json([sha256(regular(study.HERE/f).read_bytes().replace(
        b'\r\n',b'\n')).hexdigest() for f in files]))


def collect(bun, root, pairs, label, net):
    # Clean in E1503 calls the unchanged categorical sampler. Keep its
    # batch size, streams and every policy setting apart from this clock.
    clock = Clock(pairs)
    play = _bind(game.play, check_rules=wide.field.current)
    ends, choices, histories = play(bun,root,pairs,[(net,net)]*len(pairs),label=label,visits=clock)
    del histories
    require([len(c) for c in choices] == [r['decisions'] for r in clock.rows]
            and len(clock.extra) == sum(r['count'] for r in clock.rows), 'Invalid rollout clock')
    return dict(pairs=pairs, ends=ends, choices=choices, counts=clock.rows, exact=clock.precise.summary())


def run(read):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available()
            and ROOT.resolve()==ROOT.absolute(), 'Local CPU only')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1503)
    torch.set_num_threads(2)
    bun = shutil.which('bun')
    field = wide.field
    if not read:
        ROOT.mkdir(exist_ok=True)
    with _claim(ROOT), TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root, field.NEW)==field.EXPECTED[field.NEW], 'Changed engine')
        net = study.restore(bun,root)
        for draw in range(study.DRAWS):
            label,pairs = study.schedule(bun,root,draw)
            key = session(bun,pairs,label)
            path = ROOT/f'{draw}.json'
            if not path.exists():
                require(not read, 'Incomplete trial')
                tape = collect(bun,root,pairs,label,net)
                require(session(bun,pairs,label)==key, 'Changed runtime')
                save(path,dict(key=key,tape=tape,pin=game.hash_json([key,tape])),exclusive=True)
            doc = json.loads(regular(path).read_bytes())
            tape = doc['tape']
            require(doc['key']==key and doc['pin']==game.hash_json([key,tape]) and tape['pairs']==pairs
                    and len(pairs)==len(tape['ends'])==len(tape['choices'])==len(tape['counts']),
                    'Wrong tape')
            print(draw,doc['pin'],json.dumps(dict(
                affected=sum(d['count']>0 for d in tape['counts']),
                extra=sum(d['count'] for d in tape['counts']),
                rows=sum(map(len,tape['choices'])),steps=sum(e['steps'] for e in tape['ends']),
                longest=max(e['steps'] for e in tape['ends']),
                wins=Counter(e['winner'] for e in tape['ends']))), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--read', action='store_true')
    run(cli.parse_args().read)
