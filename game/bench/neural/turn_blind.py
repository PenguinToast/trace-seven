"""E1214. Does evaluating later clicks help beyond changing the sampling rule?

Freeze the E1212 first plan. At each later main opportunity sample uniformly
between the two usual candidates, independently of the live policy draws.
Never send a later comparison to the simulator. The first forecast needs
no new simulation. Read the outcome of the other arms only when scoring.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import regular
from turn_replan import HERE, FIELD, TURNS, Player, audit, load, paired, require
from turn_replan_score import SHARED, report as original


ENGINE = 'c7e8ad0400701a5181f0988b7cc10a1c33dd385fdde352a67cd9bea2c4b2d978'


def uniform(seed, job, step):
    require(1 <= step < 8, 'Only revise later clicks')
    key = ['e1214', seed, job['index'], job['corp'], job['turn'], step]
    return Random(json.dumps(key)).randrange(2)


class Blind(Player):
    def respond(self, frames):
        require(all(f['branch'] == 'live' for f in frames), 'Unexpected simulations')
        answers = super().respond(frames)
        for j, f in enumerate(frames):
            if not isinstance(answers[j], list):
                continue
            i, step = f['i'], f['round']
            item = self.pending.pop(i)
            bit = uniform(self.config['seed'], self.config['jobs'][i], step)
            choice = answers[j][bit]
            item.update(searched=False, chosen=choice)
            answers[j] = self.record(i, choice)
        return answers


def schedule(grid, start):
    jobs = [dict(index=i, turn=TURNS[(i + int(grid == 'b')) % 2], corp=corp)
            for i in range(start, start+24) for corp in FIELD]
    return dict(seed=f'turn-replan-e1212-shared-{grid}', jobs=jobs, worlds=2)


def plans(rows, config):
    require(len(rows) == len(config['jobs']), 'Wrong batch size')
    for r, job in zip(rows, config['jobs'], strict=True):
        require(all(r[k] == v for k, v in job.items()), 'Wrong pair or turn')
    return [r['first']['roots'][0].copy() if r['first']['roots'] else None for r in rows]


def play(proc, actor, config, fixed):
    player = Blind(actor, config, 'adaptive', fixed)
    message = config
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        packet = json.loads(proc.stdout.readline())
        for result in packet['results']:
            player.finish(result)
        if packet['done']:
            require(not packet['batch'] and not player.pending and len(player.ends) == len(config['jobs'])
                    and set(player.rows) == {'live'}, 'Incomplete or contaminated control')
            return [player.ends[i] for i in range(len(fixed))], player.rows['live']
        message = player.respond(packet['batch'])


def validate(config, rows, controls):
    fixed = plans(rows, config)
    for job, ref, root, other in zip(config['jobs'], rows, fixed, controls, strict=True):
        require(other['roots'][:1] == ([] if root is None else [root]), 'Different first plan')
        require((other['kind'] == 'terminal' and other['winner'] in ('runner','corp')) or
                (other['kind'] == 'invalid' and other['winner'] is None and other['steps'] == 3000),
                'Bad control outcome')
        for step, decision in enumerate(other['roots'][1:], 1):
            bit = uniform(config['seed'], job, step)
            require(step == decision['round'] and not decision['searched'] and 'values' not in decision and
                    len(set(decision['moves'])) == len(decision['moves']) == 2 and
                    decision['chosen'] == decision['moves'][bit], 'Wrong coin or forecast used')
        audit(ref['first'], other, True)
        audit(ref['adaptive'], other, True)


def encode(data):
    return json.dumps(data, sort_keys=True, allow_nan=False).encode()


def digest(data):
    return sha256(data).hexdigest()


def code():
    value = {k: digest(regular(HERE/k).read_bytes()) for k in
             ('turn_blind.py', 'turn_replan.py', 'offline/turn_replan.ts', 'offline/turn_branch.ts', 'worlds.ts')}
    require(value['turn_replan.py'] == SHARED and value['offline/turn_replan.ts'] == ENGINE,
            'Changed planning code')
    return value


def inputs(directory, grid):
    return directory/f'turn-replan-e1212-shared-{grid}'


def write(path, data):
    if not path.exists():
        raw = encode(data)
        new = path.with_suffix(f'.{os.getpid()}.partial')
        with new.open('xb') as f:
            f.write(raw)
        os.link(new, path)
        new.unlink()
    require(json.loads(regular(path).read_bytes()) == data, 'Conflicting publication')


def follow(directory, grid):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1212)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)
    runtime = shutil.which('bun')
    require(runtime, 'Bun required')
    dest = directory/f'turn-blind-e1214-{grid}'
    dest.mkdir(exist_ok=True)
    require(dest.resolve() == dest.absolute(), 'Linked output')
    identity = dict(code=code(), pins=pins, torch=str(torch.__version__),
                    runtime=subprocess.check_output([runtime, '--version'], text=True).strip())
    cmd = [runtime, '--no-install', '--no-env-file', 'bench/neural/offline/turn_replan.ts']
    results = {}
    with _claim(dest), subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE,
                                       stdout=subprocess.PIPE, encoding='utf8') as proc:
        try:
            for start in range(0, 144, 24):
                config = schedule(grid, start)
                source = inputs(directory, grid)/f'{start}.json'
                while not source.exists() or time.time() - source.stat().st_mtime < 1:
                    time.sleep(10)
                raw = regular(source).read_bytes()
                rows = json.loads(raw)
                spec = dict(source=digest(raw), **identity)
                path = dest/source.name
                if not path.exists():
                    began = time.perf_counter()
                    records, count = play(proc, actor, config, plans(rows, config))
                    validate(config, rows, records)
                    require(code() == identity['code'], 'Worker changed')
                    write(path, dict(spec=spec, records=records, decisions=count, seconds=time.perf_counter()-began))
                body = regular(path).read_bytes()
                record = json.loads(body)
                require(record['spec'] == spec, 'Different control')
                validate(config, rows, record['records'])
                results[path.name] = digest(body)
                print(grid, start, record['decisions'], round(record['seconds'], 2), flush=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker error')
        finally:
            if proc.poll() is None:
                proc.kill()
        write(dest/'complete.json', results)


def report(directory):
    parent = original(directory, 'shared')
    rows, pins = [], {}
    for grid in ('a', 'b'):
        folder = directory/f'turn-blind-e1214-{grid}'
        raw = regular(folder/'complete.json').read_bytes()
        pins[grid] = digest(raw)
        files = json.loads(raw)
        require(len(files) == 6, 'Incomplete control')
        header = json.loads(regular(inputs(directory, grid)/'result.json').read_bytes())
        e = header['evidence']
        for start in range(0, 144, 24):
            key = f'{start}.json'
            raw = regular(folder/key).read_bytes()
            source = regular(inputs(directory, grid)/key).read_bytes()
            require(digest(raw) == files[key] and digest(source) == header['files'][key], 'Changed results')
            record, originals = json.loads(raw), json.loads(source)
            spec = record['spec']
            require(spec['source'] == digest(source) and spec['code'] == code() and
                    all(spec[k] == e[k] for k in ('runtime','torch','pins')) and
                    all(v == e['code'][k] for k, v in spec['code'].items() if k != 'turn_blind.py'),
                    'Different simulators or policies')
            validate(schedule(grid, start), originals, record['records'])
            rows.extend(dict(r, coin=c) for r, c in zip(originals, record['records'], strict=True))
    def group(items):
        return dict(games=len(items), wins=sum(r['coin']['winner'] == 'runner' for r in items),
                    capped=sum(r['coin']['kind'] != 'terminal' for r in items),
                    adaptive_vs_coin=paired(items, 'adaptive', 'coin'), coin_vs_first=paired(items, 'coin', 'first'))
    fields = [('all', FIELD), ('transfer', FIELD[:2]), *((k, (k,)) for k in FIELD)]
    return dict(parent=parent, controls=pins, panels={k: group([r for r in rows if r['corp'] in f]) for k,f in fields})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('--follow', choices=('a', 'b'))
    args = cli.parse_args()
    if args.follow:
        follow(args.directory, args.follow)
    else:
        print(encode(report(args.directory)).decode())
