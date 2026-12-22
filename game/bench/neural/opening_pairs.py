"""E1238. Fork two Runner openings on archived training registrations.

Run opening_pairs.py SLOT in operator game/ with CPU Torch and pinned Bun.
Use --limit for a small isolated rehearsal. Publish only complete audited pairs.
"""
import argparse
from contextlib import ExitStack
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
from io import BytesIO
import json
import os
from pathlib import Path
from random import Random
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import turn_capture as archive
import draw_slope as source
from dual_report import require
from native import Manual, POLICY_LIMIT
from native_audit import audit_games
from native_forward import Forward
from plan_features import main_menu

REFERENCE = 'c86ef3b305af00926cc26d3e348f7c49ea462594dfbda569af3393f2c782971b'
LABEL = 'E1238'
SEATS = ('corp', 'runner')


def pin(path):
    return sha256(path.read_bytes()).hexdigest()


def save(file, data):
    with file.open('xb') as out:
        out.write(json.dumps(data, sort_keys=True, allow_nan=False, separators=(',', ':')).encode())


def proposal(logits, seed):
    """Best scoring move vs runner-up or an equiprobable other legal move."""
    require(len(logits) > 1 and np.isfinite(logits).all(), 'Empty or invalid proposal')
    order = np.argsort(-logits, kind='stable')
    rng = Random(seed)
    broad = rng.random() < .5
    rival = rng.choice(order[1:]) if broad else order[1]
    return [int(order[0]), int(rival)], broad


def target(slot, i):
    return 2 + Random(f'{LABEL}/round/{slot}/{i}').randrange(6)


def root_index(slot, i, state, size):
    return size > 1 and main_menu(state) and state[2] >= target(slot, i)


def row_state(item):
    return np.frombuffer(item['row'], dtype='<i2', count=48, offset=8)


def load(slot):
    import circuit_panels
    import list_gradient as original
    field = circuit_panels.study(sustain=True)
    require(field.reference() == REFERENCE and pin(source.EXE) == source.ACTOR, 'Changed reference or simulator')
    path = (field.source/circuit_panels.SOURCE/'bench/neural/model.py').resolve(strict=True)
    spec = spec_from_file_location('e1238_model', path)
    model = module_from_spec(spec)
    spec.loader.exec_module(model)
    course, jobs, registration = source.inputs()
    records = source.metadata(course, jobs)
    source.validate(records, registration, source.read(archive.BASE, archive.PIN))
    name, lane, _, _, work, moves, evidence = jobs[slot]
    raw = source._bind(original.parents, cache=source.study)(course)[name, lane]
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass'
            and state['config'] == dict(width=192, depth=3, mechanics=True), 'Changed parent recipe')
    net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
    stamp = dict(slot=slot, registration=registration, original=records[slot], model=pin(path),
                 actor=source.ACTOR, reference=REFERENCE, study=LABEL)
    return net.eval().requires_grad_(False), stamp, json.loads(work), moves, evidence


def play(path, net, slot, tape, evidence, folder):
    spec = json.loads(path.read_bytes())
    n = spec['games']
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    config = dict(version=2, parallel=n, maxSteps=POLICY_LIMIT, seed=spec['seed'])
    forward = Forward(net, None, 2*n, optimized=True)
    sims = [Manual(path, source.EXE, shadow=True) for _ in range(2)]
    streams = [{(i, s): Random(f'{LABEL}/suffix/{slot}/{i}/{s}') for i in range(n) for s in SEATS}
               for _ in sims]
    ends = [[None]*n for _ in sims]
    roots = [None]*n
    captured = []
    with ExitStack() as stack:
        drivers = [stack.enter_context(sim([], config, jobs, None)) for sim in sims]
        hook = net.policy[-1].register_forward_pre_hook(lambda m, a: captured.append(a[0]))
        stack.callback(hook.remove)
        tick = 0
        while any(d.remaining[0] for d in drivers):
            batches = []
            for arm, driver in enumerate(drivers):
                frame = driver.receive(0) if driver.remaining[0] else dict(results=[], batch=[])
                for end in frame['results']:
                    i = end['i']
                    require(ends[arm][i] is None and end['winner'] in SEATS,
                            f'Incomplete branch {slot}/{arm}/{i}')
                    ends[arm][i] = end
                batches.append({r['i']: r for r in frame['batch']})
            batch, mapping = [], []
            replies = [{}, {}]
            for arm, current in enumerate(batches):
                for i, item in current.items():
                    if roots[i] is None:
                        require(batches[1-arm].get(i) == item, 'Unpaired live prefix')
                        if arm:
                            continue
                    batch.append(dict(item, i=arm*n+i))
                    mapping.append((arm, i))
            if not batch:
                require(not any(d.remaining[0] for d in drivers), 'Missing decisions')
                break
            logits, values, _, _ = forward.step(batch, bf16=False)
            z, = captured
            captured.clear()
            scores = logits.numpy()
            require(np.isfinite(values.numpy()).all(), 'Nonfinite value')
            cdf = np.cumsum(logits.softmax(-1).numpy(), axis=1, dtype=np.float64)
            for j, ((arm, i), item) in enumerate(zip(mapping, batch, strict=True)):
                s = item['side']
                size = int.from_bytes(item['row'][2:4], 'little')
                require(abs(cdf[j, size-1]-1) < 1e-5, 'Invalid probabilities')
                root = roots[i]
                if root is None:
                    state = row_state(item)
                    if not root_index(slot, i, state, size):
                        replies[0][i] = replies[1][i] = tape[i][tick]
                        continue
                    require(s == 'runner' and len(drivers[0].trace[i]) == tick
                            and drivers[0].hashes[i].digest() == drivers[1].hashes[i].digest(),
                            'Different histories before choice')
                    actions, broad = proposal(scores[j, :size], f'{LABEL}/menu/{slot}/{i}')
                    features = z[j, :size]
                    layer = net.policy[-1]
                    check = torch.nn.functional.linear(features, layer.weight, layer.bias)
                    require(torch.allclose(check[:, 1], logits[j, :size], atol=2e-5, rtol=1e-5),
                            'Wrong move encoding')
                    roots[i] = dict(tick=tick, turn=int(state[2]), digest=drivers[0].hashes[i].hexdigest(),
                                    actions=actions, broad=broad, scores=scores[j, :size].tolist(),
                                    z=features.half().numpy(), value=float(values[j]), future=[[], []])
                    # Each arm now owns both seats' private memories. A slot
                    # is never reused and no history follows a hypothetical move.
                    h = forward._history
                    h[2*(n+i):2*(n+i+1)].copy_(h[2*i:2*i+2])
                    replies[0][i], replies[1][i] = actions
                    continue
                if s == 'runner' and size > 1 and len(root['future'][arm]) < 2:
                    state = row_state(item)
                    if main_menu(state):
                        future = root['future'][arm]
                        while len(future) < 2 and state[2] >= root['turn']+len(future)+1:
                            future.append(float(values[j]))
                replies[arm][i] = (int(np.searchsorted(cdf[j, :size-1], streams[arm][i, s].random(), side='right'))
                                  if size > 1 else 0)
            for arm, driver in enumerate(drivers):
                if driver.pending:
                    driver.send(0, [replies[arm][i] for i, _ in driver.pending])
            tick += 1
            if tick % 250 == 0:
                print('steps', tick, 'active', len(batch), 'roots', sum(bool(r) for r in roots), flush=True)
    for i, root in enumerate(roots):
        if root is None:
            require(all(sim.trace[i] == tape[i] and sim.digests[i] == evidence[i]['digest'] for sim in sims),
                    'Changed unforked game')
        else:
            t = root['tick']
            for arm, sim in enumerate(sims):
                require(sim.trace[i][:t] == tape[i][:t] and sim.trace[i][t] == root['actions'][arm],
                        'Wrong opening or prefix')
    for arm, sim in enumerate(sims):
        save(folder/f'arm-{arm}.json', dict(trace=sim.trace, ends=ends[arm], digests=sim.digests))
    arrays = [root.pop('z') for root in roots if root]
    with (folder/'features.npy').open('xb') as out:
        np.save(out, np.concatenate(arrays), allow_pickle=False)
    save(folder/'roots.json', roots)
    return sum(map(len, arrays)), [sum(r['steps'] for r in lane) for lane in ends]


def verify(folder):
    for arm in range(2):
        data = json.loads((folder/f'arm-{arm}.json').read_bytes())
        audit = audit_games(folder/'work.json', 'bun', 3, data['ends'], data['trace'], data['digests'])
        save(folder/f'audit-{arm}.json', audit)
        print('audited', arm, len(audit), flush=True)


def run(slot, limit):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available() and
            slot in range(4) and 8 <= limit <= 430, 'Expected CPU training replay')
    torch.set_num_threads(3)
    torch.use_deterministic_algorithms(True)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    folder = Path(f'.neural/opening-pairs-e1238-{slot}-{limit}').absolute()
    require(folder.parent.resolve(strict=True) == folder.parent, 'Unexpected destination')
    folder.mkdir()
    started = perf_counter()
    net, stamp, spec, moves, evidence = load(slot)
    spec.update(games=limit, parallel=limit, pairs=spec['pairs'][:limit])
    path = folder/'work.json'
    save(path, spec)
    print('loaded', slot, limit, stamp['original']['parent'], flush=True)
    with torch.inference_mode():
        options, steps = play(path, net, slot, moves, evidence, folder)
    print('played', options, steps, round(perf_counter()-started, 2), flush=True)
    verify(folder)
    require(pin(source.EXE) == source.ACTOR, 'Simulator changed')
    stamp.update(games=limit, code=pin(Path(__file__)), files={p.name: pin(p) for p in folder.iterdir()})
    save(folder/'proof.json', stamp)
    print('verified', pin(folder/'proof.json'), round(perf_counter()-started, 2), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int)
    cli.add_argument('--limit', type=int, default=430)
    run(**vars(cli.parse_args()))
