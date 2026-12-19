"""Measure whether the critic can rank binary moves on separate continuations.

From game/ use CPU Torch, one thread and a fresh ignored directory.
No learning, search, teacher moves, development panels or confirmation.
"""
import argparse
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import random
import sys
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import update_transfer as transfer


EXE = Path('.neural/phase-e556/trace7-sim.exe')
SIM = '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191'
JOB = 'ppo-428-a'
SIDES = ('corp', 'runner')
LAGS = (1, 2, 8, 32)


def assignment(lane, deal):
    """Each block has four target depths for each seat. No future information."""
    plan = [(side, depth) for side in SIDES for depth in (4, 16, 32, 64)]
    random.Random(f'581/target/{lane}/{deal//8}').shuffle(plan)
    return plan[deal % 8]


def rollout(path, net, tape, lane, draw, move, folder):
    from native import Manual, POLICY_LIMIT
    from native_audit import audit_games
    from native_forward import Forward
    sim = Manual(path, EXE, shadow=True)
    n = sim.spec['games']
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    config = dict(version=2, parallel=sim.spec['parallel'], maxSteps=POLICY_LIMIT, seed=sim.spec['seed'])
    forward = Forward(net, None, n, optimized=True)
    ends, roots = [None]*n, [None]*n
    targets = [assignment(lane, i) for i in range(n)]
    seen = [0]*n
    # Independent across draws. Within a draw, both alternatives share the
    # k-th uniform on each seat's k-th subsequent voluntary menu.
    streams = {(i, s): random.Random(f'581/play/{lane}/{i}/{draw}/{s}') for i in range(n) for s in SIDES}
    with sim([], config, jobs, None) as driver:
        while driver.remaining[0]:
            frame = driver.receive(0)
            for end in frame['results']:
                require(end['winner'] in SIDES, f"Unsupported branch {lane}/{draw}/{move}/{end['i']}")
                ends[end['i']] = end
            batch = frame['batch']
            if not batch:
                break
            logits, value, *_ = forward.step(batch, bf16=False)
            prob = logits.softmax(-1).numpy()
            cdf = np.cumsum(prob, axis=1, dtype=np.float64)
            forecasts = value.numpy()
            require(np.isfinite(cdf).all() and np.isfinite(forecasts).all(), 'Nonfinite forecast')
            answers = []
            for j, (item, (i, size)) in enumerate(zip(batch, driver.pending, strict=True)):
                side = item['side']
                require(i == item['i'] and abs(cdf[j, size-1]-1) < 1e-5, 'Bad policy row')
                target, skip = targets[i]
                if roots[i] is None:
                    index = len(driver.trace[i])
                    original = tape[i][index]
                    if side == target and size > 1:
                        seen[i] += 1
                        if seen[i] > skip and size == 2:
                            roots[i] = dict(index=index, seat=side, skip=skip, ordinal=seen[i],
                                            prefix=driver.hashes[i].hexdigest(), p=float(prob[j, 1]),
                                            v=float(forecasts[j]), future=[])
                            answers.append(move)
                            continue
                    answers.append(original)
                elif size == 1:
                    answers.append(0)
                else:
                    future = roots[i]['future']
                    if side == target and len(future) < max(LAGS):
                        future.append(float(forecasts[j]))
                    u = streams[i, side].random()
                    answers.append(int(np.searchsorted(cdf[j, :size-1], u, side='right')))
            driver.send(0, answers)
    tag = f'{lane}-{draw}-{move}'
    evidence = dict(lane=lane, draw=draw, move=move, roots=roots, choices=sim.trace)
    with (folder/(tag+'.json')).open('x') as out:
        json.dump(evidence, out, allow_nan=False)
    audit = audit_games(path, 'bun', 4, ends, sim.trace, sim.digests)
    with (folder/(tag+'.audit.json')).open('x') as out:
        json.dump(audit, out)
    return sum(r is not None for r in roots), sum(a['steps'] for a in audit)


def collect(folder, games):
    import torch
    import model
    require(8 <= games <= 432 and games % 8 == 0, 'Use whole balanced blocks')
    folder.mkdir()
    with EXE.open('rb') as exe:
        require(file_digest(exe, 'sha256').hexdigest() == SIM, 'Unexpected simulator')
    files = transfer.inputs(JOB, Path('.neural'))
    raw = files['scratch.pt']
    schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), schema, 'cpu')
    require(state['metadata']['teacher_free'] is True and schema['profile'] == 'manual-compact-9-pass',
            'Expected frozen Scratch')
    net.eval().requires_grad_(False)
    torch.set_num_threads(1)
    with torch.inference_mode():
        for lane in (0, 1):
            key = f'lane{lane}/0000'
            spec = json.loads(files[key+'.json'])
            spec.update(games=games, parallel=min(games, spec['parallel']), pairs=spec['pairs'][:games])
            path = folder/f'deals-{lane}.json'
            path.write_text(json.dumps(spec))
            tape = json.loads(files[key+'.choices.json'])[:games]
            for draw in (0, 1):
                for move in (0, 1):
                    start = perf_counter()
                    roots, steps = rollout(path, net, tape, lane, draw, move, folder)
                    print(json.dumps(dict(lane=lane, draw=draw, move=move, roots=roots,
                                          verified=games, steps=steps, seconds=perf_counter()-start)), flush=True)
    hashes = {p.name: sha256(p.read_bytes()).hexdigest() for p in sorted(folder.glob('*.json'))}
    manifest = dict(job=JOB, archive=transfer.JOBS[JOB], simulator=SIM, games=games, hashes=hashes)
    data = json.dumps(manifest, sort_keys=True).encode()
    (folder/'manifest.json').write_bytes(data)
    print(sha256(data).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--games', type=int, default=112)
    args = parser.parse_args()
    collect(args.folder, args.games)
