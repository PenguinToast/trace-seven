"""E1507. Reproduce a capped frozen-policy batch including all observed decisions.

Use turn_limit.py ARM DRAW after a single E1503 cap. Recover only the
original policy draws. These transcripts are provisional until replayed.
No training and no replacement deal or altered sampler.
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
from types import SimpleNamespace

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_discovery as study
from turn_discovery import _bind, _claim, regular, require, game, wide, Visits

LIMIT = 24000
ROOT = study.ROOT/'limits'
FAILURES = {
    ('clean', 1): (11, 'b27bca437a7f458ec4ae1b72b154a2ec35c379e4f25fe7273fbed5d7147e3af2'),
    ('hold', 1): (11, 'a1fca56363296715ad2d38c85940a8ca78dfb22a23d1ddd677b0f2f3593b76dc'),
}


def evidence(arm, draw, pairs):
    deal, pin = FAILURES[arm, draw]
    path = Path(f'.neural/turn-{arm}-e1503.err')
    raw = regular(path).read_bytes()
    message = 'error: Unfinished game '+pairs[deal]['seed']
    require(sha256(raw).hexdigest() == pin and
            [s for s in raw.splitlines() if s.startswith(b'error:')] == [message.encode()]
            and not (study.ROOT/arm/f'{draw}.json').exists(), 'Changed original cap')
    return deal, pin, message


class Capture(study.Probe):
    """Journal the same actor packets even if a final result is missing."""
    def __init__(self, arm, n):
        super().__init__(arm, n)
        self.choices = [[] for _ in range(n)]
        self.digests = [sha256() for _ in range(n)]
        self.results = {}
        self.active = []

    def readline(self):
        line = self.source.readline()
        if line:
            packet = json.loads(line)
            for end in packet['results']:
                i = end['deal']
                require(i not in self.results, 'Duplicate result')
                self.results[i] = dict(end, digest=self.digests[i].hexdigest())
            self.active = [e['i'] for e in packet['batch']]
        return line

    def dispatch(self, seats, rows, *args):
        result = super().dispatch(seats, rows, *args)
        for (i, _), row, (a, *_) in zip(seats, rows, result, strict=True):
            self.choices[i].append(a)
            h = self.digests[i]
            h.update(row.nbytes.to_bytes(4,'little'))
            h.update(row)
            h.update(a.to_bytes(4,'little'))
        return result

    def capture(self, bun, root, pairs, net, label, deal, message):
        collect = torch.inference_mode()(_bind(game.batch.collect.__wrapped__, dispatch=self.dispatch))
        visits = Visits()
        ids = {k:i for i,k in enumerate(net.spec['cardIds'], 1)}
        wide.field.current(root)
        with TemporaryDirectory() as tmp:
            path = Path(tmp)/'pairs.json'
            game.store(path, pairs)
            cmd = [*game.command(bun, root, 'expanded_round'), '--play', path]
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE) as proc:
                try:
                    self.source = proc.stdout
                    collect(SimpleNamespace(stdout=self, stdin=proc.stdin), pairs, ids, net, visits=visits,
                            label=label)
                    raise RuntimeError('Did not reproduce the cap')
                except ValueError as exc:
                    if str(exc) != 'Premature TS exit':
                        raise
                    require(proc.wait(timeout=30) != 0 and self.active == [deal]
                            and [s for s in proc.stderr.read().splitlines() if s.startswith(b'error:')]
                            == [message.encode()], 'Different failure site')
                finally:
                    if proc.poll() is None:
                        proc.kill()
                        proc.wait()
        wide.field.current(root)
        require(set(self.results) == set(range(len(pairs)))-{deal}
                and 0 < len(self.choices[deal]) <= LIMIT, 'Unidentified censoring')
        self.results[deal] = dict(deal=deal, winner=None, steps=LIMIT,
                                  passes=LIMIT-len(self.choices[deal]), digest=self.digests[deal].hexdigest())
        return dict(pairs=pairs, ends=[self.results[i] for i in range(len(pairs))], choices=self.choices,
                    logs=[[t.record() for t in turns] for turns in self.logs], visits=visits.summary())


def identity(bun, arm, label, pairs, pin):
    return dict(study.session(bun, arm, label, pairs), failure=pin, limit=LIMIT,
                collector=sha256(regular(Path(__file__).resolve()).read_bytes().replace(b'\r\n',b'\n')).hexdigest())


def run(arm, draw):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and ROOT.resolve() == ROOT.absolute(), 'Only local CPU')
    bun = shutil.which('bun')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1503)
    torch.set_num_threads(2)
    field = wide.field
    target = ROOT/arm
    target.mkdir(parents=True, exist_ok=True)
    require(target.resolve() == target.absolute(), 'Linked output')
    with _claim(target), TemporaryDirectory() as tmp:
        path = target/f'{draw}.json'
        require(not path.exists(), 'Already captured')
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root, field.NEW) == field.EXPECTED[field.NEW], 'Changed engine')
        net = study.restore(bun, root)
        label, pairs = study.schedule(bun, root, draw)
        deal, pin, message = evidence(arm, draw, pairs)
        key = identity(bun, arm, label, pairs, pin)
        tape = Capture(arm,len(pairs)).capture(bun, root, pairs, net, label, deal, message)
        require(key == identity(bun, arm, label, pairs, pin), 'Changed collection')
        game.store(path, dict(identity=key, tape=tape, digest=game.hash_json([key,tape])))
        raw = study.read(path,key)
        print('Captured', arm, draw, raw['digest'], raw['tape']['ends'][deal], flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('arm', choices=study.ARMS)
    cli.add_argument('draw', type=int)
    run(**vars(cli.parse_args()))
