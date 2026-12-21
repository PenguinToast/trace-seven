"""E1212. Replan remaining Runner clicks on an ordinary development turn.

The sampled, first-only and adaptive arms have separate games and identical
live random streams. Synthetic continuations share uniforms across moves,
never with live play. Stop each simulation at the next Runner turn.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _sample
from controls import reference_hash
from dual_report import require
from model import batch_rows, state_width
from plans_field import paired
from turn_field import load
from turn_horizon import FIELD, TURNS
from wire import words


ARMS = ('sample', 'first', 'adaptive')


def rank(moves, paths, worlds):
    """A failed reconstruction invalidates both options. Ties keep the draw."""
    require(len(set(moves)) == len(moves) == 2 and worlds > 0 and
            set(paths) == {(a, w) for a in moves for w in range(worlds)}, 'Incomplete comparison')
    if None in paths.values():
        return moves[0], None
    require(all(-1 <= v <= 1 for v in paths.values()), 'Invalid leaf value')
    q = [sum(paths[a, w] for w in range(worlds))/worlds for a in moves]
    return moves[int(q[1] > q[0])], q


def reuse(item, fixed):
    """Only the pre-action forecast may cross arms, never the real continuation."""
    require(fixed is not None and set(fixed) == set(item) | {'values', 'chosen'}
            and item['round'] == 0 and item['searched'] and item == {k: fixed[k] for k in item},
            'Different first observation or candidates')
    scores = fixed['values']
    require(scores is None or (len(scores) == 2 and all(-1 <= q <= 1 for q in scores)), 'Invalid shared scores')
    move = item['moves'][int(scores is not None and scores[1] > scores[0])]
    require(move == fixed['chosen'], 'Changed first pick')
    item.update(values=scores, chosen=move)
    return move


class Player:
    def __init__(self, actor, config, arm, fixed=None):
        require(arm in ARMS, 'Unknown intervention')
        self.actor, self.config, self.arm = actor, config, arm
        self.fixed = fixed
        self.zero = torch.zeros(state_width(actor))
        self.states, self.streams, self.pending = {}, {}, {}
        self.leaves, self.paths, self.ends = {}, {}, {}
        self.roots = [[] for _ in config['jobs']]
        self.trace = [sha256() for _ in config['jobs']]
        self.rows = Counter()

    def record(self, i, move):
        self.trace[i].update(move.to_bytes(4, 'little'))
        return move

    def source(self, f):
        i, b, a, w, side = (f[k] for k in ('i', 'branch', 'candidate', 'world', 'side'))
        require(0 <= i < len(self.roots) and i not in self.ends, 'Invalid game')
        job = self.config['jobs'][i]
        r = -1
        if b == 'live':
            require(a == w == -1 and side == 'runner' and i not in self.pending, 'Invalid live frame')
        else:
            r = f['round']
            require(b == 'sample' and side in ('corp', 'runner') and not f['root']
                    and i in self.pending and self.pending[i]['round'] == r
                    and a in self.pending[i]['moves'] and 0 <= w < self.config['worlds']
                    and (i, r, a, w) not in self.paths, 'Unknown synthetic branch')
        key = (i, b, r, a, w, side)
        if key not in self.streams:
            draws = [self.config['seed'], job['index'], job['corp'], job['turn'], b, r, w, side]
            self.streams[key] = Random(json.dumps(draws))
            # The same observation is never incorporated twice. Live memory
            # already includes this root, but no sample's imagined reactions.
            self.states[key] = (self.states[i, 'live', -1, -1, -1, 'runner'].clone()
                                if b == 'sample' and side == 'runner' else self.zero)
        return key

    @torch.inference_mode()
    def respond(self, frames):
        if frames[0]['kind'] == 'pick':
            require(all(f['kind'] == 'pick' for f in frames) and
                    len(frames) == len(self.pending) and {f['i'] for f in frames} == set(self.pending),
                    'Unexpected pick batch')
            return [self.pick(f) for f in frames]
        require(all(f['kind'] == 'decision' and f['branch'] == frames[0]['branch'] for f in frames),
                'Mixed reality and simulation')
        seats = [self.source(f) for f in frames]
        require(len(set(seats)) == len(frames), 'Duplicate prompt')
        rows = [words(f['row']) for f in frames]
        inputs = batch_rows(rows, self.actor.device, self.actor.spec)
        memory = torch.stack([self.states[s] for s in seats])
        logits, values, _, hidden = self.actor(*inputs, hidden=memory, compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        moves = _sample(scores, seats, self.streams)
        answers = []
        for j, (s, f, move) in enumerate(zip(seats, frames, moves, strict=True)):
            i, branch, r, a, w, side = s
            n = f['count']
            require(rows[j][1] == n and 0 <= move < n and np.isfinite(scores[j, :n]).all()
                    and not np.isfinite(scores[j, n:]).any(), 'Malformed menu')
            self.states[s] = hidden[j].clone()
            self.rows[branch] += 1
            if branch == 'sample':
                if f['ownTurn'] == 1:
                    key = (i, r, a, w)
                    require(side == 'runner' and f['main'] and key not in self.leaves, 'Invalid landmark')
                    self.leaves[key] = float(values[j])
                    move = None
            else:
                self.trace[i].update(len(rows[j]).to_bytes(4, 'little'))
                self.trace[i].update(rows[j])
                if f['root']:
                    step = f['round']
                    require(step == len(self.roots[i]) < 8 and f['main'] and n > 1 and len(f['kinds']) == n
                            and f['turn'] == self.config['jobs'][i]['turn']
                            and f['clicks'] >= (1 if step else 2), 'Invalid planning opportunity')
                    other = next(int(k) for k in np.argsort(-scores[j, :n], kind='stable') if k != move)
                    pair = [move, other]
                    search = self.arm == 'adaptive' or (self.arm == 'first' and not step)
                    item = dict(round=step, clicks=f['clicks'], prefix=self.trace[i].hexdigest(),
                                moves=pair, kinds=[f['kinds'][m] for m in pair], searched=search)
                    self.roots[i].append(item)
                    if self.arm == 'adaptive' and not step:
                        answers.append(self.record(i, reuse(item, self.fixed[i])))
                        continue
                    if search:
                        self.pending[i] = item
                        answers.append(pair)
                        continue
                    item.update(chosen=move)
                self.record(i, move)
            answers.append(move)
        return answers

    def finish(self, e):
        i, kind = e['i'], e['kind']
        require(0 <= i < len(self.roots) and i not in self.ends, 'Invalid result')
        if e['branch'] == 'live':
            require(i not in self.pending and ((kind == 'terminal' and e['winner'] in ('corp', 'runner'))
                    or (kind == 'invalid' and e['reason'] == 'step-limit')), 'Missing live outcome')
            self.ends[i] = dict(kind=kind, winner=e.get('winner'), steps=e['steps'],
                                digest=self.trace[i].hexdigest(), roots=self.roots[i])
            return
        key = (i, e['round'], e['candidate'], e['world'])
        require(e['branch'] == 'sample' and i in self.pending and key[1] == self.pending[i]['round']
                and key[2] in self.pending[i]['moves'] and 0 <= key[3] < self.config['worlds']
                and key not in self.paths and ((key in self.leaves) == (kind == 'horizon')), 'Invalid leaf')
        if kind == 'horizon':
            self.paths[key] = self.leaves.pop(key)
        elif kind == 'terminal':
            require(e['winner'] in ('corp', 'runner'), 'Unknown winner')
            self.paths[key] = 1. if e['winner'] == 'runner' else -1.
        else:
            require(kind == 'invalid', 'Unknown sample result')
            self.paths[key] = None
            self.rows['invalid:'+e['reason']] += 1

    def pick(self, f):
        i, r = f['i'], f['round']
        item = self.pending.pop(i)
        require(item['round'] == r, 'Incorrect decision')
        paths = {(a, w): v for (idx, step, a, w), v in self.paths.items() if (idx, step) == (i, r)}
        move, values = rank(item['moves'], paths, self.config['worlds'])
        item.update(chosen=move, values=values)
        return self.record(i, move)


def play(proc, actor, config, arm, fixed=None):
    require((fixed is not None) == (arm == 'adaptive'), 'Expected first-click comparison')
    player = Player(actor, config, arm, fixed)
    message = config
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        packet = json.loads(proc.stdout.readline())
        for result in packet['results']:
            player.finish(result)
        require(packet['done'] == (not packet['batch']), 'Malformed packet')
        if packet['done']:
            require(not player.leaves and not player.pending and len(player.ends) == len(config['jobs']),
                    'Incomplete turn')
            return player.ends, player.rows
        message = player.respond(packet['batch'])


def audit(a, b, shared_first=False):
    """Before the first differing click, every live menu and action must match."""
    for j, (x, y) in enumerate(zip(a['roots'], b['roots'])):
        require(all(x[k] == y[k] for k in ('prefix', 'moves', 'kinds', 'clicks', 'round')),
                'Changed live prefix')
        if shared_first and not j:
            require(x['searched'] and y['searched'] and x['chosen'] == y['chosen'], 'Different first plan')
        if x['chosen'] != y['chosen']:
            return j
    require(all(a[k] == b[k] for k in ('digest', 'steps', 'winner', 'kind')) and
            len(a['roots']) == len(b['roots']), 'Divergence without an intervention')
    return None


def summary(rows):
    def panel(items):
        return dict(games=len(items), opportunities=sum(bool(row['sample']['roots']) for row in items),
                    initial=sum(row['initial'] is not None for row in items),
                    revised=sum(row['revised'] is not None for row in items),
                    wins={arm: sum(row[arm]['winner'] == 'runner' for row in items) for arm in ARMS},
                    capped={arm: sum(row[arm]['kind'] != 'terminal' for row in items) for arm in ARMS},
                    first=paired(items, 'first', 'sample'), adaptive=paired(items, 'adaptive', 'sample'),
                    revisions=paired(items, 'adaptive', 'first'))
    return {k: panel([row for row in rows if row['corp'] in foes])
            for k, foes in [('all', FIELD), ('transfer', FIELD[:2]), *((f, (f,)) for f in FIELD)]}


def run(grid, folder, games=8, batch=8, tag='pilot'):
    require(0 < batch <= games <= 144 and games % batch == 0 and games % 2 == 0
            and tag.isalnum(), 'Bad schedule')
    torch.manual_seed(1212)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)
    runtime = shutil.which('bun')
    require(runtime, 'Bun required')
    seed = f'turn-replan-e1212-{tag}-{grid}'

    def evidence():
        return dict(grid=grid, seed=seed, games=games, batch=batch, worlds=2, pins=pins,
                    reference=reference_hash(), torch=str(torch.__version__),
                    runtime=subprocess.check_output([runtime, '--version'], text=True).strip(),
                    code={f: sha256((HERE/f).read_bytes()).hexdigest() for f in
                          ('turn_replan.py', 'offline/turn_replan.ts', 'offline/turn_branch.ts',
                           'turn_field.py', 'turn_horizon.py', 'plans_field.py', 'worlds.ts')})

    prior = evidence()
    folder.mkdir(exist_ok=False)
    rows, files = [], {}
    counts, elapsed = {a: Counter() for a in ARMS}, Counter()
    started = perf_counter()
    cmd = [runtime, '--no-install', '--no-env-file', 'bench/neural/offline/turn_replan.ts']
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            for start in range(0, games, batch):
                jobs = [dict(index=i, turn=TURNS[(i + int(grid == 'b')) % 2], corp=corp)
                        for i in range(start, start+batch) for corp in FIELD]
                chunk = [dict(job) for job in jobs]
                for arm in ARMS:
                    t = perf_counter()
                    fixed = None
                    if arm == 'adaptive':
                        fixed = [row['first']['roots'][0].copy() if row['first']['roots'] else None
                                 for row in chunk]
                    outcomes, count = play(proc, actor, dict(seed=seed, worlds=2, jobs=jobs), arm, fixed)
                    counts[arm].update(count)
                    elapsed[arm] += perf_counter()-t
                    for i, row in enumerate(chunk):
                        row[arm] = outcomes[i]
                    print(start, arm, dict(count), round(perf_counter()-started, 2), flush=True)
                for row in chunk:
                    row['initial'] = audit(row['sample'], row['first'])
                    row['revised'] = audit(row['first'], row['adaptive'], True)
                rows.extend(chunk)
                raw = json.dumps(chunk, allow_nan=False).encode()
                name = f'{start}.json'
                with (folder/name).open('xb') as out:
                    out.write(raw)
                files[name] = sha256(raw).hexdigest()
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker failed')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(prior == evidence() and len(rows) == len(FIELD)*games, 'Changed study')
    result = dict(evidence=prior, files=files, summary=summary(rows), counts=counts,
                  by_arm=elapsed, elapsed=perf_counter()-started)
    with (folder/'result.json').open('x') as out:
        json.dump(result, out, sort_keys=True, allow_nan=False)
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('folder', type=Path)
    cli.add_argument('--games', type=int, default=8)
    cli.add_argument('--batch', type=int, default=8)
    cli.add_argument('--tag', default='pilot')
    print(json.dumps(run(**vars(cli.parse_args()))['summary']['all'], allow_nan=False))
