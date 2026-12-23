"""E1531. Pair a Runner opening with a named later main action.

From operator game/ run intent_plan.py GRID SHARD [--pilot]. Grid a/b,
shard 0/1. Only development deals. One sampled scenario proposes moves.
Three other scenarios compare them, including failed proposals at zero
gain. Separate real continuations never see simulated action indices.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_sequence as first
from click_sequence import require, save
import intent_key
from span_window import _bind
from turn_horizon import evaluate


END = '6e62e4271b0fc3efd495770bd5096b281732be5cea2569644db64b7591be1bb7'
OUTPUT = first.ROOT/'intent-plan-e1531'
STAGES = dict(current=(1, 2, 3), future=(4, 5, 6, 7))
ARMS = ('plain', 'opening', *(k+'_'+a for k in STAGES for a in ('release', 'rank', 'named')))
SLOTS = range(1, 8)
WORLDS = range(4)


def slot(anchor, frame, ordinal):
    """Positions 1..3 after the opening, 4..7 next turn. Never slide a skipped turn."""
    age = frame['turn']-anchor
    if first.voluntary(frame) and age in (0, 1) and 0 <= ordinal < 3+age:
        return (4 if age else 1)+ordinal
    return None


def select(table, names):
    """Column zero is discovery only. Prefer no commitment, then original opening."""
    if table is None:
        return dict.fromkeys(ARMS, [0, 0, None])
    t = np.asarray(table, dtype=float)
    require(t.shape == (2, 8, 4) and (np.abs(t) <= 1).all()
            and all(len(group) == 7 for group in names) and len(names) == 2, 'Bad search')
    q = t[:, :, 1:].mean(axis=-1)
    opening = int(q[:, 0].argmax())
    plans = dict(plain=[0, 0, None], opening=[opening, 0, None])
    for stage, slots in STAGES.items():
        candidates = [(opening, 0)]
        candidates.extend((b, j) for b in (0, 1) for j in slots if names[b][j-1] is not None)
        b, j = max(candidates, key=lambda k: q[k])
        for arm in ('release', 'rank', 'named'):
            plans[stage+'_'+arm] = [b, j, names[b][j-1] if j else None]
    return plans


def compact_step(path):
    end = path['end']
    if end['kind'] == 'terminal':
        require(end['winner'] in ('runner', 'corp'), 'Missing terminal result')
        return 1. if end['winner'] == 'runner' else -1.
    if end['kind'] == 'horizon':
        return path['value']
    require(end['kind'] == 'invalid', 'Bad endpoint')
    return None


class Planner(first.Sequence):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.stage = config['stage']
        self.calls = Counter()
        self.suggestions, self.events = {}, {}
        require(self.preview == (self.stage != 'live'), 'Wrong worker')

    def draw(self, key, f):
        i, branch, _, world, seat = key
        job = self.config['jobs'][i]
        bucket = 'click' if first.voluntary(f) else f['phase']
        stream = key, f['turn'], bucket
        if stream not in self.rng:
            address = (self.config['seed'], job['index'], job['turn'], seat, f['turn'], bucket,
                       world if seat == 'corp' else None, branch == 'live')
            self.rng[stream] = Random('intent-e1531/'+json.dumps(address))
        return self.rng[stream].random()

    def decide(self, f, key, scores, board, actions, ordinary):
        i, branch, a, w, side = key
        job = self.config['jobs'][i]
        age = f['turn']-job['turn']
        if not first.voluntary(f) or age not in (0, 1):
            return ordinary
        addr = key, age
        j = slot(job['turn'], f, self.calls[addr])
        self.calls[addr] += 1
        if j is None:
            return ordinary
        tag = (i, a, w)
        if self.stage == 'discovery':
            if w != 0:
                return ordinary
        elif j != job['slot']:
            return ordinary
        n = f['count']
        other = scores[:n].copy()
        other[ordinary] = -np.inf
        ranked = int(other.argmax())
        keys = intent_key.menu(board, actions[:n])
        if self.stage == 'discovery':
            self.suggestions.setdefault(tag, [None]*7)[j-1] = intent_key.propose(keys, ordinary, ranked)
            return ordinary
        wanted = job['names'][self.roots[i]['moves'].index(a)][j-1] if self.preview else job['wanted']
        move, status = intent_key.apply(keys, wanted, ordinary, ranked, job['arm'])
        require(tag not in self.events, 'Repeated proposal')
        self.events[tag] = dict(status=status, ordinary=ordinary, ranked=ranked, taken=move,
                                prefix=None if self.preview else self.history[i].hexdigest())
        return move

    @torch.inference_mode()
    def predict(self, frames):
        # The original root protocol already checks the sampled opening
        # and its highest ranked distinct alternative, including the prefix.
        if frames[0]['branch'] == 'live':
            return super().predict(frames)
        keys = [self.source(f) for f in frames]
        require(len(set(keys)) == len(keys), 'Repeated trajectory')
        rows = [first.words(f['row']) for f in frames]
        x = first.batch_rows(rows, self.actor.device, self.actor.spec)
        logits, values, _, hidden = self.actor(*x, hidden=torch.stack([self.states[k] for k in keys]),
                                              compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        draws = np.array([self.draw(k, f) for k, f in zip(keys, frames, strict=True)])
        moves = first._sample(scores, keys, self.streams, draws=draws)
        for u, (f, key) in enumerate(zip(frames, keys, strict=True)):
            i, branch, a, w, seat = key
            n = f['count']
            require((branch == 'sample') == self.preview and not f['root'] and n == rows[u][1]
                    and 0 <= moves[u] < n and np.isfinite(scores[u, :n]).all()
                    and not np.isfinite(scores[u, n:]).any(), 'Wrong menu')
            self.states[key] = hidden[u].clone()
            self.rows[branch] += 1
            if self.preview:
                if f['ownTurn'] == 2:
                    require(seat == 'runner', 'Wrong value seat')
                    self.paths[i, a, w] = dict(value=float(values[u]))
                    moves[u] = None
                    continue
            else:
                require(seat == 'runner', 'Private seat')
                h = self.history[i]
                h.update(len(rows[u]).to_bytes(4, 'little'))
                h.update(rows[u])
            moves[u] = self.decide(f, key, scores[u], x[1][u], x[2][u], moves[u])
            if not self.preview:
                h.update(moves[u].to_bytes(4, 'little'))
        return moves

    def result(self):
        out = []
        for i, job in enumerate(self.config['jobs']):
            root = self.roots.get(i)
            if self.preview and root:
                lines = [[self.paths[i, a, w] for w in WORLDS] for a in root['moves']]
                values = [[compact_step(p) for p in group] for group in lines]
                names = [self.suggestions.get((i, a, 0), [None]*7) for a in root['moves']]
                states = [[self.events.get((i, a, w), {}).get('status') for w in WORLDS] for a in root['moves']]
                out.append(dict(root=root, values=values, names=names, statuses=states,
                                steps=sum(p['end']['steps'] for group in lines for p in group)))
            else:
                a = root['moves'][job['code'] >> 3] if root else -1
                end = self.outcomes[i, a]
                out.append(dict(root=root, winner=end['winner'], kind=end['kind'], steps=end['steps'],
                                event=self.events.get((i, a, -1)), trace=self.history[i].hexdigest()))
        return out


play = _bind(evaluate, Rollout=Planner)

def prepare(jobs, discovery):
    batch = []
    for job, record in zip(jobs, discovery, strict=True):
        names = record.get('names', [[None]*7 for _ in range(2)])
        for j in range(8):
            if not j or names[0][j-1] or names[1][j-1]:
                batch.append(dict(**job, names=names, slot=j, arm='named'))
    return batch


def decisions(jobs, discovery, forecasts):
    results = []
    stream = iter(forecasts)
    for job, d in zip(jobs, discovery, strict=True):
        root = d['root']
        issue = None if root else 'no-root'
        names = d.get('names', [[None]*7 for _ in range(2)])
        table, statuses = [[None]*8 for _ in range(2)], [[None]*8 for _ in range(2)]
        cost = d['steps'] if root else 0
        for candidate in prepare([job], [d]):
            r = next(stream)
            require(r['root'] == root, 'Changed discovery prefix')
            if not root:
                require(r == d, 'Changed common miss')
                continue
            cost += r['steps']
            j = candidate['slot']
            for b in range(2):
                table[b][j] = r['values'][b]
                statuses[b][j] = r['statuses'][b]
                for w, v in enumerate(table[b][j]):
                    if v is None or d['values'][b][w] is None:
                        issue = 'incomplete'
                    elif statuses[b][j][w] not in ('rank', 'different'):
                        require(v == table[b][0][w], 'Non-intervention changed value')
                    if j and names[b][j-1] and w == 0:
                        require(statuses[b][j][w] == 'rank', 'Discovery action changed')
        if root:
            for b in range(2):
                for j in SLOTS:
                    if table[b][j] is None:
                        table[b][j] = table[b][0]
        values = None if issue else table
        results.append(dict(**job, root=root, issue=issue, names=names, steps=cost, table=values,
                            statuses=statuses, choices=select(values, names)))
    require(next(stream, None) is None, 'Extra plan results')
    return results


def schedule(rows):
    return [dict(**{k: row[k] for k in ('index', 'turn', 'corp', 'grid')},
                 code=b << 3, slot=j, wanted=name, arm=arm.split('_')[-1])
            for row in rows for arm in ARMS for b, j, name in [row['choices'][arm]]]


def join(rows, games):
    require(len(games) == len(rows)*len(ARMS), 'Wrong number of games')
    out = []
    for i, row in enumerate(rows):
        require(row['choices'] == select(row['table'], row['names']), 'Changed planned choices')
        block = games[i*len(ARMS):(i+1)*len(ARMS)]
        group = dict(zip(ARMS, block, strict=True))
        equivalent = {}
        for arm, r in group.items():
            require(r['root'] == row['root'] and ((r['kind'] == 'terminal' and r['winner'] in ('corp','runner'))
                    or (r['kind'] == 'invalid' and r['winner'] is None)), 'Changed live prefix or result')
            opening, j, name = row['choices'][arm]
            e = r['event']
            actual = (0, None)
            if e:
                require(j and name and e['ordinary'] != e['ranked'] and e['prefix']
                        and e['status'] in ('rank', 'different', 'absent', 'ordinary'), 'Bad switch record')
                switch = e['status'] in ('rank', 'different') and not arm.endswith('_release')
                require(switch == (e['taken'] != e['ordinary']), 'Wrong applied move')
                if switch:
                    require((e['taken'] == e['ranked']) == (arm.endswith('_rank') or e['status']=='rank'),
                            'Bad rank control')
                    actual = (j, e['taken'])
            outcome = tuple(r[k] for k in ('trace', 'winner', 'kind', 'steps'))
            require(equivalent.setdefault((opening, actual), outcome) == outcome, 'Drift on identical actions')
        for stage in STAGES:
            visits = [group[stage+'_'+arm]['event'] for arm in ('release','rank','named')]
            prefixes = [None if not e else [e[k] for k in ('status','ordinary','ranked','prefix')] for e in visits]
            require(prefixes[0] == prefixes[1] == prefixes[2], 'Different observations before the proposal')
        out.append(dict(**row, games=group))
    return out


def pins(grid):
    folder = first.ROOT/'advance-field-e1442'
    raw = (folder/'through-240.json').read_bytes()
    require(sha256(raw).hexdigest() == END and first.reference_hash() == first.REFERENCE, 'Changed Advance field')
    pin = json.loads(raw)['panels']['advance-'+grid][f'lane{"ab".index(grid)}-240']['sha']
    bun = shutil.which('bun')
    require(bun, 'Missing Bun')
    files = (*first.SCRIPTS, 'offline/turn_rollout.ts', 'offline/turn_branch.ts', 'click_sequence.py',
             'turn_horizon.py', 'turn_exact.py', 'span_window.py', 'turn_field.py', 'peer_follow.py',
             'intent_plan.py', 'intent_key.py')
    evidence = dict(report=END, runner=pin, reference=first.REFERENCE, torch=str(torch.__version__),
                    bun=subprocess.check_output([bun, '--version'], text=True).strip(),
                    code={f: sha256((first.HERE/f).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for f in files})
    return evidence, folder/'weights'/(pin+'.pt'), bun


def seed_for(grid, pilot):
    return 'intent-'+('pilot' if pilot else 'dev')+'-e1531-'+grid


def review(folder, grid, start, evidence, pilot=False):
    tag = folder/f'{grid}-{start}.preview.json'
    raw = tag.read_bytes()
    pre = json.loads(raw)
    require(pre['seed'] == seed_for(grid, pilot) and pre['evidence'] == evidence
            and decisions(first.schedule(grid, start), pre['discovery'], pre['forecasts']) == pre['rows'],
            'Changed precommit')
    return pre['rows'], sha256(raw).hexdigest()


def verify(folder, grid, start, evidence, pilot=False):
    rows, pin = review(folder, grid, start, evidence, pilot)
    actual = json.loads((folder/f'{grid}-{start}.live.json').read_bytes())
    require(actual['preview'] == pin, 'Stale execution')
    return join(rows, actual['games'])


def read():
    results = []
    for g in 'ab':
        evidence = pins(g)[0]
        for start in range(0, 144, first.WIDTH):
            results.extend(verify(OUTPUT, g, start, evidence))
    return results


def run(grid, shard, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1531)
    torch.use_deterministic_algorithms(True)
    evidence, weights, bun = pins(grid)
    actor = first.Shared(first.policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    folder = first.ROOT/'intent-pilot-e1531' if pilot else OUTPUT
    folder.mkdir(exist_ok=True)
    seed = seed_for(grid, pilot)
    clock = perf_counter()
    with first.worker(bun, first.SCRIPTS[0]) as sim, first.worker(bun, first.SCRIPTS[1]) as live:
        for start in range(shard*first.WIDTH, 2*first.WIDTH if pilot else 144, 2*first.WIDTH):
            path = folder/f'{grid}-{start}.preview.json'
            end = folder/f'{grid}-{start}.live.json'
            jobs = first.schedule(grid, start)
            if not path.exists():
                require(not end.exists(), 'Missing precommit')
                def forecast(stage, tasks):
                    return play(sim, actor, dict(stage=stage, seed=seed, worlds=4, jobs=tasks, limit=3000))
                d, c1 = forecast('discovery', jobs)
                f, c2 = forecast('score', prepare(jobs, d))
                save(path, dict(discovery=d, forecasts=f, rows=decisions(jobs, d, f),
                                evidence=evidence, seed=seed, counts=[c1, c2]), exclusive=True)
            rows, pin = review(folder, grid, start, evidence, pilot)
            if not end.exists():
                games, counts = play(live, actor, dict(stage='live', seed=seed, worlds=0, jobs=schedule(rows),
                                                      limit=3000))
                join(rows, games)
                save(end, dict(preview=pin, games=games, counts=counts), exclusive=True)
            rows = verify(folder, grid, start, evidence, pilot)
            print(grid, start, round(perf_counter()-clock, 2), 'issues', sum(bool(r['issue']) for r in rows),
                  'frames', actor.seen, 'unique', actor.unique, flush=True)
    require(pins(grid)[0] == evidence, 'Changed runtime')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('shard', type=int, choices=(0, 1))
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
