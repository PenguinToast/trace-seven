"""E1284. Repair only E1282 groups with nonidentical duplicate network reads.

Run from operator game/. Pass original and repair pins to turn_exact_read.py.
The worker reproduces all six arms of each affected game from the beginning.
"""
from argparse import ArgumentParser
from hashlib import sha256
from itertools import combinations
import os
from pathlib import Path
import shutil
import sys
from time import perf_counter

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import require, regular
from span_window import _bind
import turn_course as game
from turn_course_read import HORIZONS, WORK, read
from turn_replan import audit
from turn_stakes import engine, save


# Flag nonidentical reads exactly. This limit is solely a guard against
# replaying a real disagreement as numerical variation in the same path.
LIMIT = 32 * torch.finfo(torch.float32).eps


class Shared:
    """Single forward result per distinct visible input AND recurrent state."""
    def __init__(self, actor):
        self.actor = actor
        self.width, self.device, self.spec = actor.width, actor.device, actor.spec
        self.state_width = getattr(actor, 'state_width', actor.width)
        self.seen = self.unique = 0

    def __call__(self, state, board, actions, *, hidden, compute_belief):
        require(not compute_belief and state.device.type == 'cpu' and not self.actor.training,
                'Expected frozen CPU policy')
        # E1282 already separates all live and synthetic batches. Never share
        # an RNG, a trajectory, a mutable recurrent state, or a future step.
        inputs = (state, board, actions, hidden)
        raw = [x.numpy() for x in inputs]
        keys, keep, inverse = {}, [], []
        for i, row in enumerate(zip(*raw, strict=True)):
            key = tuple(v.tobytes() for v in row)
            if key not in keys:
                keys[key] = len(keep)
                keep.append(i)
            inverse.append(keys[key])
        self.seen += len(inverse)
        self.unique += len(keep)
        if len(keep) == len(inverse):
            return self.actor(state, board, actions, hidden=hidden, compute_belief=False)
        take = torch.tensor(keep)
        place = torch.tensor(inverse)
        s, b, a, h = (v.index_select(0, take) for v in inputs)
        logit, value, _, memory = self.actor(s, b, a, hidden=h, compute_belief=False)
        return logit[place], value[place], None, memory[place]


def discrepancies(row):
    """Select groups solely on common observations, up to and including a first split."""
    counts = dict(probabilities=0, forecasts=0, rankings=0, maximum=0.)
    for left, right in combinations(game.ARMS, 2):
        a, b = row[left], row[right]
        j = audit(a, b)
        stop = len(a['roots']) if j is None else j+1
        for x, y in zip(a['roots'][:stop], b['roots'][:stop], strict=True):
            p = x['probability'], y['probability']
            require(all(len(q) == 2 and all(0 <= v <= 1 for v in q) for q in p),
                    'Bad proposal probabilities')
            counts['probabilities'] += p[0] != p[1]
            counts['maximum'] = max(counts['maximum'], *(abs(l-r) for l,r in zip(*p, strict=True)))
            if (left, right) not in HORIZONS:
                continue
            earlier = y['earlier'][left]
            errors = [abs(l-r) for u,v in zip(x['paths'], earlier, strict=True)
                      for l,r in zip(u, v, strict=True) if l is not None and r is not None]
            if any(errors):
                counts['maximum'] = max(counts['maximum'], *errors)
                counts['forecasts'] += 1
                counts['rankings'] += game.decision(dict(x, paths=earlier))[0] != x['chosen']
    require(counts['maximum'] <= LIMIT, 'Large discrepancy on a shared input')
    return counts


def reconcile(row, replay):
    """Compare every replay against both the paired arms and the unmodified game."""
    require(all(row[k] == replay[k] for k in ('index','grid','corp')), 'Different game')
    game.check(replay)
    require(discrepancies(replay)['maximum'] == 0, 'Nonidentical replay duplicates')
    changes = {}
    for arm in game.ARMS:
        a, b = row[arm], replay[arm]
        j = audit(a, b)
        stop = len(a['roots']) if j is None else j+1
        for x, y in zip(a['roots'][:stop], b['roots'][:stop], strict=True):
            require(x['turn'] == y['turn'] and x['greedy'] == y['greedy']
                    and all(abs(l-r) <= LIMIT for l,r in zip(x['probability'],y['probability'],strict=True)),
                    'Changed live proposal on replay')
            if arm in game.ARMS[3:]:
                require(all((l == r) or (l is not None and r is not None and abs(l-r) <= LIMIT)
                            for u,v in zip(x['paths'], y['paths'], strict=True)
                            for l,r in zip(u,v,strict=True)), 'Changed simulated continuation on replay')
        if j is not None:
            require(arm in game.ARMS[3:] and all(t['values'] is not None and
                    abs(t['values'][0]-t['values'][1]) <= 2*LIMIT for t in (a['roots'][j], b['roots'][j])),
                    'First change outside a numerical tie')
            changes[arm] = dict(round=j, old=a['winner'], new=b['winner'])
    return changes


def evidence(grid, bun):
    stamp = game.evidence(grid, bun)
    require(stamp['reference'] == game.REFEREE, 'Changed game engine')
    return dict(original=stamp, replay=sha256(regular(Path(__file__).resolve()).read_bytes()
                                              .replace(b'\r\n', b'\n')).hexdigest())


def subset(grid, start, jobs):
    schedule = game.config(grid, start)
    names = [(j['index'], j['corp']) for j in jobs]
    require(names and len(names) == len(set(names)) and all(j['grid'] == grid for j in jobs),
            'Empty or repeated replay group')
    schedule['jobs'] = [x for x in schedule['jobs'] if (x['index'], x['corp']) in names]
    require([(x['index'], x['corp']) for x in schedule['jobs'][::len(game.ARMS)]] == names,
            'Unexpected replay jobs')
    return schedule


def run(directory, grid, first, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1282)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    before = evidence(grid, bun)
    original = directory/f'turn-course-e1282-{grid}-{first}'
    out = directory/f'turn-exact-e1284-{grid}-{first}'
    offsets, = (batch for batch in WORK if batch[0] == first)
    manifest = read(original/'result.json', pin)
    require(manifest['evidence'] == before['original'] and
            set(manifest['files']) == {f'{i}.json' for i in offsets}, 'Different original')
    actor = Shared(game.load(grid))
    out.mkdir()
    files = {}
    with engine(bun, 'turn_course.ts') as proc:
        for start in offsets:
            name = f'{start}.json'
            batch = read(original/name, manifest['files'][name])
            jobs = batch['schedule']['jobs'][::len(game.ARMS)]
            require(batch['schedule'] == game.config(grid,start), 'Changed schedule')
            selected = []
            for row, job in zip(batch['rows'], jobs, strict=True):
                require((row['grid'],row['index'],row['corp']) == (grid,job['index'],job['corp']),
                        'Reordered game')
                game.check(row)
                if discrepancies(row)['maximum']:
                    selected.append(row)
            print(grid, start, len(selected), 'replay groups', flush=True)
            t = perf_counter()
            rows = []
            if selected:
                schedule = subset(grid, start, selected)
                play = _bind(game.play, config=lambda *args: schedule)
                rows = play(proc, actor, grid, start)
                for row, replay in zip(selected, rows, strict=True):
                    reconcile(row, replay)
            files[name] = save(out/name, dict(rows=rows, elapsed=perf_counter()-t))
            print(grid, start, files[name], 'rows', actor.seen, 'unique', actor.unique, flush=True)
    require(evidence(grid, bun) == before, 'Changed worker')
    print('Verified', save(out/'result.json', dict(evidence=before, pin=pin, files=files,
                                                   seen=actor.seen, unique=actor.unique)), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('first', type=int, choices=[v[0] for v in WORK])
    cli.add_argument('pin')
    run(**vars(cli.parse_args()))
