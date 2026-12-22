"""E1285. Keep E1282 batch slots on numerical review. No outcome-based retries."""
from argparse import ArgumentParser
from hashlib import sha256
import os
from pathlib import Path
import shutil
import sys
from time import perf_counter

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import turn_course as game
from turn_course_read import read, WORK
import turn_exact as replay
from checkpoint_window import regular, require
from turn_stakes import engine, save


class Aligned(replay.Shared):
    """Keep the original rows and padding. Fan out the first result of exact copies."""
    def __call__(self, state, board, actions, *, hidden, compute_belief):
        require(not compute_belief and state.device.type == 'cpu' and not self.actor.training,
                'Expected frozen CPU policy')
        first, source = {}, []
        inputs = (state, board, actions, hidden)
        for i, row in enumerate(zip(*(x.numpy() for x in inputs), strict=True)):
            key = tuple(v.tobytes() for v in row)
            source.append(first.setdefault(key, i))
        self.seen += len(source)
        self.unique += len(first)
        out = self.actor(state, board, actions, hidden=hidden, compute_belief=False)
        if len(source) == len(first):
            return out
        take = torch.tensor(source)
        logits, values, _, memory = out
        return logits[take], values[take], None, memory[take]


def digest():
    return sha256(regular(Path(__file__).resolve()).read_bytes().replace(b'\r\n', b'\n')).hexdigest()


def run(directory, grid, offset, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1282)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    before = dict(worker=replay.evidence(grid, bun), aligned=digest())
    first, = (v[0] for v in WORK if offset in v)
    source = directory/f'turn-course-e1282-{grid}-{first}'
    result = read(source/'result.json', pin)
    name = f'{offset}.json'
    batch = read(source/name, result['files'][name])
    require(result['evidence'] == before['worker']['original'] and
            batch['schedule'] == game.config(grid, offset), 'Changed original batch')
    target = directory/f'turn-aligned-e1285-{grid}-{offset}.json'
    require(not target.exists(), 'Existing replay')
    actor = Aligned(game.load(grid))
    with engine(bun, 'turn_course.ts') as proc:
        t = perf_counter()
        rows = game.play(proc, actor, grid, offset)
        elapsed = perf_counter()-t
    require(before == dict(worker=replay.evidence(grid, bun), aligned=digest()), 'Changed worker')
    proof = save(target, dict(evidence=before, pin=pin, offset=offset, rows=rows, elapsed=elapsed,
                              seen=actor.seen, unique=actor.unique))
    print('Recorded', proof, flush=True)
    for old, new in zip(batch['rows'], rows, strict=True):
        replay.reconcile(old, new)
    print('Verified', proof, flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('offset', type=int)
    cli.add_argument('pin')
    run(**vars(cli.parse_args()))
