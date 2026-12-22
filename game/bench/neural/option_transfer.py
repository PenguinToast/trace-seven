"""E1317. Evaluate frozen two-round Runner heads on ordinary development games.

From operator game/, run option_transfer.py SHARD. All five policies use
the same TS referee, opening and random streams. No outcome, opponent
response or diagnostic is an input to the policy.
"""
from argparse import ArgumentParser
from collections import Counter
from contextlib import ExitStack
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
from torch.nn.functional import linear

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from controls import reference_hash
import model
import option_field as field
from option_clock import Clock
from option_flow import Flow
from plan_features import main_menu
import turn_robust
import turn_switch as ts


GROUPED = 'e2d7ce2a62b3282499a93eba2a766dc21efc27da7f0fbea56efd23b153be0b6d'
PARENT = 'cc73a679df03f6497aa64f2e15dff307605fe0607b100c939716d71c351ecdfa'
REFERENCE = 'ac4a0fa627cd82409d4f8c6c4a78db1df6a2e1f0701fe49b16535b163e4fbd90'
REFEREE = 'a6b3b74dba1a6b1e87e37c52a64f41560d314dc2f4375f59193137baa5a4707a'
ARMS = ('parent', 'plain', 'hold', 'grouped', 'collapsed')
FIELD = ('medium', 'guarded', 'hard')
WIDTH, SHARDS, TEMPERATURE = 4, 6, .6
SEED = 'transfer-e1317-a'


def manifest():
    bun = subprocess.check_output([shutil.which('bun'), '--version'], text=True).strip()
    files = ['option_transfer.py', 'option_flow.py', 'option_clock.py', 'option_field.py',
             'option_policy.py', 'turn_switch.py', 'turn_horizon.py', 'offline/turn_branch.ts', ts.WORKER]
    code = {f: sha256((ts.HERE/f).read_bytes()).hexdigest() for f in files}
    require(code[ts.WORKER] == REFEREE and reference_hash() == REFERENCE and bun == '1.4.4'
            and str(torch.__version__) == '2.9.1+cu130', 'Changed runtime or referee')
    return dict(parent=PARENT, heads=dict(field.PINS, grouped=GROUPED), code=code, engine=REFERENCE,
                bun=bun, torch=str(torch.__version__), seed=SEED, registrations=turn_robust.ORDER,
                arms=list(ARMS), opponents=list(FIELD), temperature=TEMPERATURE, width=WIDTH, shards=SHARDS)


def frozen(root):
    spec, pairs, _ = field.schedule(root)
    require(list(field.pilot.observers(root, field.SLOT))[-1][1] == PARENT, 'Changed Ascent parent')
    net = list(field.pilot.policies(root, field.SLOT))[-1]
    require(net.spec == dict(model.schema(2, 'bun'), profile='manual-compact-9-pass'), 'Changed card inputs')
    heads = field.heads(root, PARENT, spec, pairs, extra={'grouped': GROUPED})
    require(len(turn_robust.families()) == 144, 'Incomplete registrations')
    return net, heads


def offsets(shard):
    require(type(shard) is int and 0 <= shard < SHARDS, 'Unexpected shard')
    return range(shard*WIDTH, 144, WIDTH*SHARDS)


def jobs(start, seed=SEED):
    require(start in range(0, 144, WIDTH), 'Wrong opening offset')
    return dict(seed=seed, worlds=0, limit=ts.LIMIT, jobs=[
        dict(index=i, corp=foe, arm=k, turn=3)
        for i in range(start, start+WIDTH) for foe in FIELD for k in ARMS])


def scores(base, moves, head):
    """Every private code shares a single forward memory and observations."""
    parts = linear(moves, head.action)
    common = parts[:, :, :1]
    return base[:, None] + (common + parts[:, :, 1:]).transpose(1, 2)


def collapse(base, moves, head):
    # Average executor corrections in logit space, including their common
    # component exactly once. No dependence on private state or manager.
    weight = head.action[0] + head.action[1:].mean(0)
    return base + linear(moves, weight)


def visible(frame):
    row = ts.words(frame['row'])
    b, n = map(int, row[:2])
    require(b > 0 and n == frame['count'] and n > 0 and len(row) == 52+33*b+36*n
            and row[2] == -1 and row[3] == 0 and (row[-b:] == -1).all(),
            'Changed menu or hidden labels')
    state = row[4:52]
    require(state[2] == frame['turn'] and bool(main_menu(state)) == frame['main'], 'Changed decision clock')
    return row


class Actor(ts.Switch):
    def __init__(self, actors, config):
        self.net, self.heads = actors
        self.rows = Counter()
        zero = torch.zeros(ts.state_width(self.net))
        self.games = [ts.Game(job, zero) for job in config['jobs']]
        seeds = [f"{config['seed']}/{g.job['index']}/{g.job['corp']}" for g in self.games]
        self.rng = [Random(s+'/move') for s in seeds]
        self.plans = [Clock(2, s+'/plan') for s in seeds]
        self.flow = {i: Flow() for i, g in enumerate(self.games) if g.job['arm'] == 'grouped'}

    def base(self, compact, ids):
        args = ts.batch_rows(compact, self.net.device, self.net.spec)
        memory = torch.stack([self.games[i].memory[0] for i in ids])
        context, moves = [], []
        with ExitStack() as stack:
            for layer, target in ((self.net.value, context), (self.net.policy[-1], moves)):
                hook = layer.register_forward_pre_hook(lambda module, inputs, out=target: out.append(inputs[0]))
                stack.callback(hook.remove)
            logits, _, _, after = self.net(*args, hidden=memory, compute_belief=False)
        require(len(context) == len(moves) == 1 and moves[0].shape[:2] == logits.shape, 'Changed readout')
        return logits, after, context[0], moves[0]

    def modify(self, ids, turns, base, context, moves):
        rows = base.clone()
        prior, all_codes = {}, {}
        for name in ('hold', 'grouped'):
            head = self.heads[name]
            prior[name] = head.manager(context).log_softmax(1).numpy()
            all_codes[name] = scores(base, moves, head)
        single = {'plain': base + linear(moves, self.heads['plain'].action[0]),
                  'collapsed': collapse(base, moves, self.heads['grouped'])}
        audit = {}
        for j, (i, turn) in enumerate(zip(ids, turns, strict=True)):
            game, clock = self.games[i], self.plans[i]
            arm = game.job['arm']
            if arm in single:
                rows[j] = single[arm][j]
            elif arm in prior:
                plan, first, _ = clock.choose(turn, prior[arm][j])
                game.tally['boundaries'] += int(first)
                game.tally['spanning'] += int(turn > clock.anchor)
                rows[j] = all_codes[arm][j, plan]
                if arm == 'grouped':
                    laws = torch.cat([all_codes[arm][j], single['collapsed'][j:j+1], single['plain'][j:j+1]])
                    audit[i] = (first, prior[arm][j], (laws/TEMPERATURE).log_softmax(1).numpy())
            else:
                require(arm == 'parent', 'Wrong executor')
        return rows, audit

    @torch.inference_mode()
    def respond(self, batch):
        ids = [f['i'] for f in batch]
        require(len(set(ids)) == len(ids) and min(ids) >= 0 and max(ids) < len(self.games), 'Bad slots')
        phase = [self.games[i].phase(f) for i, f in zip(ids, batch, strict=True)]
        # Deduplicate only identical, uninterrupted histories on this opening
        # versus this opponent. All policies see the identical base logits.
        keys, inverse, unique, compact = {}, [], [], []
        for j, (i, f) in enumerate(zip(ids, batch, strict=True)):
            key = (i//len(ARMS), self.games[i].trace.digest())
            if key not in keys:
                keys[key] = len(unique)
                unique.append(j)
                compact.append(visible(f))
            k = keys[key]
            g = batch[unique[k]]
            require((f['row'], f['turn'], f['main'], f['steps'], f['count']) ==
                    (g['row'], g['turn'], g['main'], g['steps'], g['count']), 'Changed common prefix')
            inverse.append(k)
        base, after, context, moves = self.base(compact, [ids[j] for j in unique])
        logits = base[inverse]
        selected = [j for j, name in enumerate(phase) if name in ('first', 'later')]
        audit = {}
        if selected:
            loc = [inverse[j] for j in selected]
            logits[selected], audit = self.modify([ids[j] for j in selected], [batch[j]['turn'] for j in selected],
                                                   base[loc], context[loc], moves[loc])
        logp = (logits/TEMPERATURE).log_softmax(1).numpy()
        counts = np.asarray([f['count'] for f in batch])
        require(np.array_equal(np.isfinite(logp), np.arange(logp.shape[1]) < counts[:, None]), 'Changed mask')
        answers = ts._sample(logp, ids, self.rng)
        for j, (i, action) in enumerate(zip(ids, answers, strict=True)):
            game, f = self.games[i], batch[j]
            require(0 <= action < f['count'], 'Illegal answer')
            game.memory[0] = after[inverse[j]].clone()
            game.trace.update(f['row'].encode())
            game.trace.update(action.to_bytes(4, 'little'))
            game.tally[phase[j]] += 1
            if i in audit:
                first, manager, laws = audit[i]
                law = laws[:, :f['count']]
                self.flow[i].observe(f['turn'], first, manager, law[:4], law[4], law[5], action)
        self.rows.update(runner=len(batch), evaluated=len(unique))
        return answers

    def result(self):
        rows = super().result()
        for i, diagnostic in self.flow.items():
            rows[i]['flow'] = diagnostic.report()
        return rows


play = ts._bind(ts.evaluate, Rollout=Actor)


def validate(rows, config):
    total, ends = 0, {}
    for j, (row, job) in enumerate(zip(rows, config['jobs'], strict=True)):
        require({k: row[k] for k in job} == job and 0 < row['steps'] <= ts.LIMIT
                and row['winner'] in ('runner', 'corp') and len(bytes.fromhex(row['trace'])) == 32, 'Bad result')
        tally = Counter(row['tally'])
        mains = tally['first']+tally['later']
        count = mains+tally['forced']+tally['other']
        require(all(type(v) is int and v >= 0 for v in tally.values()) and count <= row['steps']
                and tally['boundaries'] <= tally['first'] and tally['spanning'] <= mains-tally['boundaries'],
                'Changed row count')
        if job['arm'] in ('hold', 'grouped'):
            require(bool(mains) == bool(tally['boundaries']), 'Missing plan')
        else:
            require(tally['boundaries'] == tally['spanning'] == 0, 'Unexpected private code')
        require(('flow' in row) == (job['arm'] == 'grouped'), 'Wrong diagnostic')
        if 'flow' in row:
            flow = row['flow']
            require(flow['opening']['count'] == tally['boundaries'] and flow['next']['count'] == tally['spanning']
                    and sum(v['count'] for v in flow.values()) == mains, 'Missing diagnostics')
        key = (j//len(ARMS), row['trace'])
        result = (row['steps'], row['winner'])
        require(ends.setdefault(key, result) == result, 'Identical play changed outcome')
        total += count
    return total


def directory(root, shard):
    return root/f'option-transfer-e1317-{shard}'


def run(shard, smoke=False):
    root = field.cpu()
    torch.set_num_threads(1)
    spec = manifest()
    actors = frozen(root)
    start = perf_counter()
    if not smoke:
        dest = directory(root, shard)
        dest.mkdir()
    files = {}
    cmd = [shutil.which('bun'), '--no-install', '--no-env-file', 'bench/neural/'+ts.WORKER]
    with subprocess.Popen(cmd, cwd=ts.HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as worker:
        try:
            for offset in offsets(shard):
                cfg = jobs(offset, 'smoke-e1317' if smoke else SEED)
                if smoke:
                    cfg['jobs'] = cfg['jobs'][:len(FIELD)*len(ARMS)]
                rows, count = play(worker, actors, cfg)
                require(validate(rows, cfg) == count['runner'], 'Missing observations')
                print(shard, offset, len(rows), dict(count), round(perf_counter()-start, 3), flush=True)
                if smoke:
                    break
                path = dest/f'{offset}.json'
                field.pilot.save(path, dict(rows=rows, counts=count))
                files[path.name] = sha256(path.read_bytes()).hexdigest()
            worker.stdin.close()
            require(worker.wait(timeout=15) == 0, 'Worker exit')
        finally:
            if worker.poll() is None:
                worker.kill()
    require(manifest() == spec, 'Changed code or referee')
    if not smoke:
        path = dest/'complete.json'
        field.pilot.save(path, dict(spec=spec, shard=shard, files=files, seconds=perf_counter()-start))
        print(sha256(path.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('shard', type=int, choices=range(SHARDS))
    cli.add_argument('--smoke', action='store_true')
    run(**vars(cli.parse_args()))
