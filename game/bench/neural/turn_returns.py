"""E1216. Read the critic on exact E1206 action continuations.

This instrument never suggests a move. Its observer sees only pre-action
Runner values and public turn markers on real post-root observations.
Use the original single-threaded CPU operator with CUDA hidden.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from time import perf_counter

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
from turn_repeat import Repeat, _bind, evaluate, locked, load, reference_hash, require, verify


RECEIPTS = {
    'a': ('a729579c7e31fca038848a4ff6da3ac72a552300f715d330cccb0f6aa85545f5',
          'cd3d9bf41aacdf3412d2f9941d23098b5017f74d531a1aef422b60ec57f32833',
          '35c58ee311b6d132f648520deb0e7bb420e4257fd0eb10cbfa438ac62b9e6928'),
    'b': ('4fb0fd82123f2ddff79ccd4e1cac36e310035917c583c05fdad001b30e6dec20',
          '40293e10c672defceac877c7b48095b2badb36c47552227f0a31dde4ac78b54d',
          '41518c08e96b689cab947ce4761ac4658c37619b18fd9d69fee7da47dbb5361d'),
}


def read(path, pin):
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed replay '+path.name)
    return json.loads(raw)


def receipts(path, grid, replica):
    require(grid in RECEIPTS and type(replica) is int and 1 <= replica <= 3, 'Invalid replay')
    root = path/f'turn-actual-e1206-{grid}'
    header = read(root/f'result-{replica}.json', RECEIPTS[grid][replica-1])
    require(header['replica'] == replica, 'Different repetition')
    return root, header


def observe(frames, values, tapes):
    for f, v in zip(frames, values, strict=True):
        require(f['branch'] == 'actual' and f['side'] == 'runner' and not f['root']
                and f['count'] > 0 and -1 <= v <= 1, 'Unexpected critic input')
        if f['count'] > 1:
            tapes.setdefault((f['i'], f['candidate']), []).append([f['turn'], f['main'], v])


class Capture(Repeat):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.tapes = {}

    def predict(self, frames):
        if frames[0]['branch'] == 'live':
            return super().predict(frames)
        forecasts = []
        def collect(module, args, outputs):
            forecasts.extend(outputs[1].reshape(-1).tolist())
        handle = self.actor.register_forward_hook(collect)
        try:
            answers = super().predict(frames)
        finally:
            handle.remove()
        observe(frames, forecasts, self.tapes)
        return answers

    def result(self):
        rows = super().result()
        for i, row in enumerate(rows):
            row['tapes'] = {str(a): self.tapes.pop((i, a), []) for a in row['root']['moves']} if row['root'] else {}
        require(not self.tapes, 'Unmatched critic tape')
        return rows


play = _bind(evaluate, Rollout=Capture)


def check(rows, expected, refs, replica):
    clean = [{k: v for k, v in r.items() if k != 'tapes'} for r in rows]
    verify(clean, refs, replica)
    require(clean == expected, 'Different replay, root, outcome or duration')
    for row in rows:
        actions = row['root']['moves'] if row['root'] else []
        require(set(row['tapes']) == set(map(str, actions)), 'Changed candidate keys')
        for key, values in row['tapes'].items():
            require(row['actual'][key]['kind'] == 'terminal' and len(values) <= row['actual'][key]['steps'],
                    'Missing terminal result')
            last = row['turn']
            for turn, main, value in values:
                require(type(turn) is int and turn >= last and type(main) is bool
                        and type(value) is float and -1 <= value <= 1, 'Invalid critic tape')
                last = turn


def run(path, grid, replica):
    root, header = receipts(path, grid, replica)
    refs, ev = locked(path, grid)
    runtime = shutil.which('bun')
    require(runtime and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and torch.get_num_threads() == 1, 'Single CPU and Bun required')
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)
    recorded = header['evidence']

    def identity():
        require(pins == recorded['pins'] == ev['pins'] and reference_hash() == ev['reference']
                and recorded['seed'] == ev['seed'] and str(torch.__version__) == ev['torch']
                and subprocess.check_output([runtime, '--version'], text=True).strip() == ev['runtime']
                and all(sha256(regular(HERE/k).read_bytes()).hexdigest() == v
                        for k, v in recorded['code'].items()), 'Different model, code or evaluator')
        return dict(grid=grid, replica=replica, receipt=RECEIPTS[grid][replica-1],
                    collector=sha256(regular(Path(__file__).resolve()).read_bytes()).hexdigest())

    spec = identity()
    target = path/f'turn-returns-e1216-{grid}-{replica}'
    target.mkdir(exist_ok=False)
    started = perf_counter()
    counts, files = Counter(), {}
    cmd = [runtime, '--no-install', '--no-env-file', 'bench/neural/offline/turn_repeat.ts']
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            for start in range(0, 144, 16):
                name = f'{replica}-{start}.json'
                expected = read(root/name, header['files'][name])
                ref = refs[3*start:3*start+48]
                jobs = [{k: r[k] for k in ('index', 'turn', 'corp')} for r in ref]
                config = dict(seed=ev['seed'], jobs=jobs, worlds=2, limit=3000, replica=replica)
                rows, counts_here = play(proc, actor, config)
                check(rows, expected, ref, replica)
                raw = json.dumps(rows, allow_nan=False, separators=(',', ':')).encode()
                with (target/name).open('xb') as out:
                    out.write(raw)
                files[name] = sha256(raw).hexdigest()
                counts.update(counts_here)
                print(grid, replica, start+16, dict(counts), round(perf_counter()-started, 2), flush=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker error')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(identity() == spec and counts == header['rows'], 'Incomplete replay')
    with (target/'complete.json').open('x') as out:
        json.dump(dict(spec=spec, files=files, counts=counts), out, sort_keys=True, allow_nan=False)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('replica', type=int, choices=(1, 2, 3))
    run(**vars(cli.parse_args()))
