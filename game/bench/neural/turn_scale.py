"""E1209. Replay fixed Runner-visible histories through later Grow checkpoints.

The parent alone plays the prefix. A second policy updates its own
recurrent memory but can never steer the game. Stop before executing
either root action. The evaluation here does not consume win labels.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import math
from pathlib import Path
import shutil
import subprocess
import sys

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from controls import reference_hash
from dual_report import require
from model import batch_rows, state_width
from turn_factor import locked, ORIGINAL
from turn_field import load, policy
from turn_horizon import FIELD, TURNS, Rollout
from wire import words


START = '564b3e00c0c9364f899e4f49ad95c171ed698280574a2060445157d242ffd989'


def inputs(folder, grid, age, pin, parent):
    require(age in (0, 120, 240) and grid in ('a', 'b'), 'Wrong Grow checkpoint')
    field = folder/'grow-field-e1201'
    reports = {}
    for when, digest in [(0, START), (age, pin)]:
        raw = (field/f'through-{when}.json').read_bytes()
        require(sha256(raw).hexdigest() == digest, 'Unpinned Grow report')
        reports[when] = json.loads(raw)
    before, after = reports[0], reports[age]
    require(all(before[k] == after[k] for k in ('controls', 'reference', 'linux_reference')),
            'Different Grow assignment')
    name, lane = 'grow-'+grid, 'lane'+str(int(grid == 'b'))
    table = after['panels'][name]
    require(table[lane+'-0'] == before['panels'][name][lane+'-0'] and table[lane+'-0']['sha'] == parent,
            'Unmatched starting policy')
    actor = table[f'{lane}-{age}']['sha']
    require((actor == parent) == (age == 0) and len(actor) == 64 and all(c in '0123456789abcdef' for c in actor),
            'Unexpected observer')
    return policy(field/'weights'/(actor+'.pt'), actor, 'manual-compact-9-pass'), actor


def preference(scores, moves):
    a, b = moves
    require(a != b and min(moves) >= 0 and max(moves) < len(scores) and np.isfinite(scores).all(),
            'Invalid root or scores')
    prob = np.exp(scores[moves]).tolist()
    # Keep even pairs that lose probability mass to a third move. Record
    # the missing support explicitly. Never divide two underflowed floats.
    log_odds = float(scores[b])-float(scores[a])
    return dict(probs=prob, mass=sum(prob), conditional=math.exp(-np.logaddexp(0., -log_odds)),
                greedy=int(np.argmax(scores)))


@torch.inference_mode()
def replay(worker, original, observer, config, *, baseline):
    refs = Rollout(original, config)
    n = len(config['jobs'])
    histories = [sha256() for _ in range(n)]
    observations = {}
    states = [torch.zeros(state_width(observer)) for _ in range(n)]
    message = config
    while True:
        worker.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        worker.stdin.flush()
        line = worker.stdout.readline()
        require(line, 'Prefix worker failed')
        packet = json.loads(line)
        for result in packet['results']:
            require(result['branch'] == 'live' and result['candidate'] == -1, 'Post-root outcome')
            refs.finish(result)
        frames = packet['batch']
        require(packet['done'] == (not frames), 'Bad prefix completion')
        if not frames:
            break
        ids = [f['i'] for f in frames]
        require(len(set(ids)) == len(frames) and all(0 <= i < n and i not in observations and
                (i, -1) not in refs.outcomes and f['side'] == 'runner' and f['branch'] == 'live'
                for i, f in zip(ids, frames)), 'Invalid decision prefix')
        moves = refs.predict(frames)
        compact = [words(f['row']) for f in frames]
        x = batch_rows(compact, observer.device, observer.spec)
        hidden = torch.stack([states[i] for i in ids])
        logits, _, _, h = observer(*x, hidden=hidden, compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        message = []
        for j, (i, f, move) in enumerate(zip(ids, frames, moves, strict=True)):
            states[i] = h[j].clone()
            histories[i].update(compact[j].nbytes.to_bytes(4, 'little'))
            histories[i].update(compact[j])
            if f['root']:
                item = preference(scores[j, :f['count']], move)
                if baseline:
                    root = refs.roots[i]
                    require(item['probs'] == root['probs'] and item['greedy'] == root['greedy'],
                            'Recurrent replay mismatch')
                observations[i] = item
                message.append(None)
            else:
                histories[i].update(move.to_bytes(4, 'little'))
                message.append(move)
    require(set(refs.outcomes) == {(i, -1) for i in range(n) if i not in observations}, 'Missing live result')
    return [dict(**job, root=refs.roots.get(i), prefix=histories[i].hexdigest(),
                 observer=observations.get(i), live=refs.outcomes.get((i, -1)))
            for i, job in enumerate(config['jobs'])]


def verify(rows, original):
    for r, old in zip(rows, original, strict=True):
        require(all(r[k] == old[k] for k in ('index', 'corp', 'turn', 'root')) and
                r['live'] == old['actual'].get('-1') and bool(r['observer']) == bool(old['root']),
                'Policy changed the prefix')


def run(grid, age, pin, output):
    original, ev = locked(output.parent, grid)
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)
    observer, digest = inputs(output.parent, grid, age, pin, pins['runner'])
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version'], text=True).strip() == ev['runtime']
            and str(torch.__version__) == ev['torch'] and pins == ev['pins'] and observer.spec == actor.spec
            and reference_hash() == ev['reference'], 'Different runtime or policy')
    def code():
        return {name: sha256((HERE/name).read_bytes()).hexdigest() for name in
                ('turn_scale.py','turn_factor.py','turn_horizon.py','turn_field.py',
                 'offline/turn_rollout.ts','offline/turn_prefix.ts')}
    proofs = code()
    rows = []
    require(not output.exists(), 'Existing replay')
    cmd = [bun, '--no-install', '--no-env-file', 'bench/neural/offline/turn_prefix.ts']
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as worker:
        try:
            for offset in range(0, 144, 16):
                jobs = [dict(index=i, turn=TURNS[(i + int(grid == 'b')) % 2], corp=corp)
                        for i in range(offset, offset+16) for corp in FIELD]
                config = dict(seed=ev['seed'], jobs=jobs, worlds=2, limit=3000)
                batch = replay(worker, actor, observer, config, baseline=age == 0)
                verify(batch, original[3*offset:3*offset+48])
                rows.extend(batch)
                print(offset+16, 'checked', flush=True)
            worker.stdin.close()
            require(worker.wait(timeout=15) == 0, 'Prefix worker exit')
        finally:
            if worker.poll() is None:
                worker.kill()
    require(code() == proofs and len(rows) == 432 and reference_hash() == ev['reference'], 'Changed replay')
    raw = json.dumps(dict(code=proofs, original=ORIGINAL, observer=digest, grid=grid, seed=ev['seed'],
                          age=age, pin=pin, rows=rows), sort_keys=True, allow_nan=False).encode()
    with output.open('xb') as handle:
        handle.write(raw)
    print('Verified', len(rows), 'games', sum(r['root'] is not None for r in rows), 'choices', sha256(raw).hexdigest())


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('age', type=int, choices=(0, 120, 240))
    cli.add_argument('pin')
    cli.add_argument('output', type=Path)
    run(**vars(cli.parse_args()))
