"""E1518. Commit at the opening to a plan spanning the next Corp turn.

Run two_round_choice.py a 0 (also a 1, b 0, b 1) from operator game/.
Only sealed E1517 previews enter the first selection. Keep the best
suffix for each opening and extend both into the next Runner turn.
Re-evaluate the ordinary second turn in the same batch as alternatives.
"""
from argparse import ArgumentParser
from collections import Counter
import json
import os
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_sequence as first
from dual_report import require
from peer_follow import save
from span_window import _bind
from turn_horizon import evaluate


ARMS = ('base', 'fixed', 'release', 'second', 'third', 'fourth', 'both', 'plain')
# Ordinary continuation, each single deviation, adjacent pairs, all four.
EXTEND = (0, 8, 4, 2, 1, 12, 3, 15)
OUTPUT = first.ROOT/'two-round-choice-e1518'


def retain(two):
    if two is None:
        return [0, 8], 0
    q = np.asarray(two, dtype=float)
    require(q.shape == (16, 4) and (np.abs(q) <= 1).all(), 'Malformed first search')
    v = q.mean(axis=1)
    return [int(v[:8].argmax()), 8+int(v[8:].argmax())], int(v.argmax())


def select(starts, base, two):
    require(0 <= starts[0] < 8 <= starts[1] < 16 and base in starts, 'Invalid beam')
    if two is None:
        return dict.fromkeys(ARMS, base << 4)
    values = np.asarray(two, dtype=float)
    require(values.shape == (16, 4) and (np.abs(values) <= 1).all(), 'Bad extensions')
    scores = values.mean(axis=1)
    def best(roots):
        # Prefer the published first turn, then ordinary follow-through on ties.
        i, j = max(((i, j) for i in roots for j in range(8)), key=lambda p: scores[8*p[0]+p[1]])
        return starts[i] << 4 | EXTEND[j]
    i = starts.index(base)
    both = best([i, 1-i])
    return dict(base=base << 4, fixed=best([i]), release=both & 240, second=both & 248,
                third=both & 252, fourth=both & 254, both=both, plain=0)


def visit(frame, anchor):
    """No missing click, skipped turn or timing choice changes the other turn."""
    if first.voluntary(frame) and frame['turn'] in (anchor, anchor+1):
        return frame['turn']-anchor
    return None


class TwoRounds(first.Sequence):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.visits, self.overrides = Counter(), Counter()

    @torch.inference_mode()
    def predict(self, frames):
        # Rollout.respond isolates the real prefix, simulations and live branches.
        branch = frames[0]['branch']
        require(all(f['branch'] == branch for f in frames), 'Mixed inference')
        if branch == 'live':
            return super().predict(frames)
        require((branch == 'sample') == self.preview, 'Wrong continuation')
        keys = [self.source(f) for f in frames]
        require(len(set(keys)) == len(keys), 'Duplicate trajectory')
        rows = [first.words(f['row']) for f in frames]
        inputs = first.batch_rows(rows, self.actor.device, self.actor.spec)
        logits, values, _, hidden = self.actor(*inputs, hidden=torch.stack([self.states[k] for k in keys]),
                                               compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        draws = np.array([self.draw(k, f) for k, f in zip(keys, frames, strict=True)])
        moves = first._sample(scores, keys, self.streams, draws=draws)
        for j, (key, f, move) in enumerate(zip(keys, frames, moves, strict=True)):
            i, _, a, w, side = key
            n = f['count']
            require(not f['root'] and f['kind'] == 'decision' and n == rows[j][1] and 0 <= move < n
                    and np.isfinite(scores[j, :n]).all() and not np.isfinite(scores[j, n:]).any(),
                    'Bad branch menu')
            job = self.config['jobs'][i]
            self.states[key] = hidden[j].clone()
            self.rows[branch] += 1
            first_turn = job['starts'][self.roots[i]['moves'].index(a)] if self.preview else job['code']
            if self.preview:
                path = self.paths.setdefault((i, a, w), {})
                if f['ownTurn']:
                    name = {1: 'one', 2: 'two'}[f['ownTurn']]
                    require(side == 'runner' and name not in path, 'Bad landmark')
                    path[name] = float(values[j])
                    if name == 'two':
                        moves[j] = None
                        continue
            t = visit(f, job['turn'])
            if t is not None:
                ordinal = self.visits[key, t]+int(t == 0)
                code = (first_turn, job['suffix'])[t]
                if first.alternate(code, f, job['turn']+t, ordinal):
                    scores[j, move] = -np.inf
                    moves[j] = int(scores[j, :n].argmax())
                    self.overrides[key, t] += 1
                self.visits[key, t] += 1
            if not self.preview:
                h = self.history[i]
                h.update(len(rows[j]).to_bytes(4, 'little'))
                h.update(rows[j])
                h.update(moves[j].to_bytes(4, 'little'))
        return moves

    def result(self):
        grouped = []
        for start in range(0, len(self.config['jobs']), 8):
            jobs = self.config['jobs'][start:start+8]
            root = self.roots.get(start)
            row = {k: jobs[0][k] for k in ('grid', 'index', 'turn', 'corp')}
            paths, outcomes = {}, []
            for j, job in enumerate(jobs):
                i = start+j
                require(self.roots.get(i) == root and all(job[t] == v for t, v in row.items()),
                        'Changed prefix')
                if self.preview and root:
                    for bit, candidate in enumerate(root['moves']):
                        for w in range(4):
                            paths[8*bit+j, w] = self.paths[i, candidate, w]
                    continue
                a = root['moves'][job['code'] >> 3] if root else -1
                end = self.outcomes[i, a]
                key = (i, 'actual', a, -1, 'runner')
                outcomes.append(dict(kind=end['kind'], winner=end['winner'], steps=end['steps'],
                                     trace=self.history[i].hexdigest(),
                                     mains=[int(bool(root))+self.visits[key, 0], self.visits[key, 1]],
                                     changes=[(job['code'] >> 3)+self.overrides[key, 0], self.overrides[key, 1]]))
            if self.preview:
                one, two, issue = first.table(paths) if root else (None, None, 'no-root')
                if one is not None:
                    # Second-turn plans cannot act before the first next-turn
                    # value is read. All eight extensions must agree there.
                    v = np.asarray(one).reshape(2, 8, 4)
                    require(np.array_equal(v, np.broadcast_to(v[:, :1], v.shape)), 'Early divergence')
                grouped.append(dict(**row, root_info=root, two=two, issue=issue,
                                    cost=sum(p['end']['steps'] for p in paths.values())))
            else:
                grouped.append(dict(**row, root_info=root, **dict(zip(ARMS, outcomes, strict=True))))
        return grouped


play = _bind(evaluate, Rollout=TwoRounds)


def previous(folder, grid, start, evidence, seed):
    path = folder/f'{grid}-{start}.preview.json'
    raw = path.read_bytes()
    data = json.loads(raw)
    require(data['seed'] == seed and data['evidence'] == evidence, 'Changed E1517 source')
    plans = []
    for job, p in zip(first.schedule(grid, start), data['rows'], strict=True):
        require(all(p[k] == v for k, v in job.items()) and p['choices'] == first.choose(p['one'], p['two'])
                and (p['issue'] is None) == (p['two'] is not None), 'Changed first-stage selection')
        starts, base = retain(p['two'])
        require(base == p['choices']['joint'], 'Wrong first-stage optimum')
        # No execution file or outcome enters the second-stage search.
        plans.append(dict(**job, starts=starts, base=base, prior=p['issue'], root_info=p['root_info']))
    return plans, first.sha256(raw).hexdigest()


def decisions(plans, previews):
    rows = []
    for plan, p in zip(plans, previews, strict=True):
        require(all(plan[k] == p[k] for k in ('grid', 'index', 'turn', 'corp', 'root_info')),
                'Cannot reproduce first search')
        require((p['issue'] is None) == (p['two'] is not None), 'Invalid second search')
        issue = plan['prior'] or p['issue']
        choices = select(plan['starts'], plan['base'], None if issue else p['two'])
        rows.append(dict(**plan, issue=issue, choices=choices, cost=p['cost']))
    return rows


def applied(code, counts):
    return tuple((bits >> (4-min(4, n))) << (4-min(4, n))
                 for bits, n in zip((code >> 4, code & 15), counts, strict=True))


def join(rows, live):
    results = []
    for p, r in zip(rows, live, strict=True):
        require(all(p[k] == r[k] for k in ('grid', 'index', 'turn', 'corp', 'root_info')),
                'Live prefix drift')
        same = {}
        for arm, code in p['choices'].items():
            out = r[arm]
            active = applied(code, out['mains'])
            require(out['changes'] == [n.bit_count() for n in active] and same.setdefault(active, out) == out,
                    'Different execution on identical decisions')
        results.append({**p, **r})
    return results


def verify(folder, grid, start, source, evidence, seed):
    plans, pin = previous(source, grid, start, evidence, seed)
    path = folder/f'{grid}-{start}.preview.json'
    pre = json.loads(path.read_bytes())
    live = json.loads((folder/f'{grid}-{start}.live.json').read_bytes())
    rows = decisions(plans, pre['previews'])
    require(pre['first'] == pin and pre['code'] == code_pin() and rows == pre['rows']
            and live['preview'] == first.digest(path), 'Broken linkage')
    return join(rows, live['rows'])


def code_pin():
    return first.sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest()


def read(folder=OUTPUT):
    rows = []
    for grid in 'ab':
        evidence, _, _ = first.pins(grid)
        for start in range(0, 144, first.WIDTH):
            rows.extend(verify(folder, grid, start, first.OUTPUT, evidence, 'click-dev-e1517-'+grid))
    return rows


def wait_for_preview(path, deadline):
    # A preview is published atomically before any real continuation.
    from time import sleep
    while not path.exists():
        require(perf_counter() < deadline, 'First stage has not published the next preview')
        sleep(10)


def run(grid, shard, pilot=False, follow=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1517)
    torch.use_deterministic_algorithms(True)
    evidence, weights, bun = first.pins(grid)
    actor = first.Shared(first.policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    source = first.ROOT/'click-pilot-e1517' if pilot else first.OUTPUT
    folder = first.ROOT/'two-round-pilot-e1518' if pilot else OUTPUT
    seed = ('click-test-' if pilot else 'click-dev-')+'e1517-'+grid
    folder.mkdir(exist_ok=True)
    clock = perf_counter()
    width = first.WIDTH
    pin = code_pin()
    with first.worker(bun, first.SCRIPTS[0]) as forecast, first.worker(bun, first.SCRIPTS[1]) as live:
        for start in range(shard*width, 2*width if pilot else 144, 2*width):
            if follow:
                wait_for_preview(source/f'{grid}-{start}.preview.json', clock+3*3600)
            plans, parent = previous(source, grid, start, evidence, seed)
            path = folder/f'{grid}-{start}.preview.json'
            end = folder/f'{grid}-{start}.live.json'
            jobs = first.schedule(grid, start)
            if not path.exists():
                require(not end.exists(), 'Missing precommit')
                batch = [dict(**job, code=0, starts=p['starts'], suffix=s)
                         for job, p in zip(jobs, plans, strict=True) for s in EXTEND]
                prev, counts = play(forecast, actor, dict(seed=seed, jobs=batch, worlds=4, limit=3000))
                save(path, dict(first=parent, previews=prev, rows=decisions(plans, prev),
                                code=pin, counts=counts), exclusive=True)
            pre = json.loads(path.read_bytes())
            require(pre['first'] == parent and pre['code'] == pin and
                    decisions(plans, pre['previews']) == pre['rows'], 'Changed second-stage selection')
            if not end.exists():
                addr = first.digest(path)
                batch = [dict(**job, code=m >> 4, suffix=m & 15)
                         for job, row in zip(jobs, pre['rows'], strict=True)
                         for m in (row['choices'][arm] for arm in ARMS)]
                games, counts = play(live, actor, dict(seed=seed, jobs=batch, worlds=0, limit=3000))
                join(pre['rows'], games)
                save(end, dict(rows=games, counts=counts, preview=addr), exclusive=True)
            rows = verify(folder, grid, start, source, evidence, seed)
            print(grid, start, round(perf_counter()-clock, 1), 'usable', sum(not r['issue'] for r in rows),
                  'frames', actor.seen, 'unique', actor.unique, flush=True)
    require(first.pins(grid)[0] == evidence and code_pin() == pin, 'Runtime changed')


if __name__ == '__main__':
    parser = ArgumentParser()
    parser.add_argument('grid', choices=('a', 'b'))
    parser.add_argument('shard', type=int, choices=(0, 1))
    parser.add_argument('--pilot', action='store_true')
    parser.add_argument('--follow', action='store_true', help='wait for the next sealed E1517 preview')
    run(**vars(parser.parse_args()))
