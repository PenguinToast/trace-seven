"""E1298. Read entire Runner menus along fixed E1238 histories.

From the operator game folder with CUDA hidden run opening_shift.py SLOT
for 0..3. Only the archived moves are ever submitted. Keep the original
batch shape, even when an unrelated game has already forked. Check the
complete parent distribution exactly before publishing observer scores.
"""
from argparse import ArgumentParser
from contextlib import ExitStack
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from native import Manual, POLICY_LIMIT
from native_forward import Forward
import opening_pairs as original
import opening_pairs_score as pairs
import plan_actions as tape


FIELDS = (
    ('sustain-field-e1148', '679cc11f31e2f1926e079d8d02ccdf0cf5b06afb930e4817d52a3e01cbb92ef6'),
    ('grow-field-e1201', '4417060350f1d9b093ee20bf2e82d00aaf7f127d3e13ad7039d7008c2f12f4d6'),
    ('reach-field-e1239', '87e24e0b8799dfb0a37c1ebe71feea0f4d9cd4bc5738fa5d4d74a454a5b59726'),
    ('ascent-field-e1268', '7feda89611540d9831717784d5dd78ca5ec25f358c3ba586e5830ed920ce98e1'),
)
AGES = (0, 207360, 311040, 414720)


def observers(folder, slot):
    prior = None
    for j, (field, digest) in enumerate(FIELDS):
        directory = folder/field
        report = json.loads(tape.checked(directory/'through-240.json', digest))
        grid = field.split('-')[0]+'-'+'ab'[slot//2]
        table = report['panels'][grid]
        start, end = (table[f'lane{slot%2}-{i}']['sha'] for i in (0, 240))
        require(start == (prior or pairs.source.PARENTS[slot]), 'Broken course chain')
        prior = end
        if j != 1:
            yield directory, start
    yield directory, end


def policies(folder, slot):
    path = folder/'relay-field-e859/.neural/bounded-ab-source/bench/neural/model.py'
    tape.checked(path, pairs.MODEL)
    spec = spec_from_file_location('e1238_model', path)
    model = module_from_spec(spec)
    spec.loader.exec_module(model)
    schema = None
    for directory, pin in observers(folder, slot):
        raw = tape.checked(directory/'weights'/(pin+'.pt'), pin)
        if schema is None:
            schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
        net, state = model.load(BytesIO(raw), schema, torch.device('cpu'))
        require(state['schema'] == schema and schema['profile'] == 'manual-compact-9-pass'
                and state['config'] == dict(width=192, depth=3, mechanics=True)
                and state['metadata']['teacher_free'] is True, 'Different policy inputs or ancestry')
        yield net.eval().requires_grad_(False)


def check_scores(scores, root):
    z = np.asarray(scores)
    require(z.shape == (len(AGES), len(root['scores'])) and z.dtype.kind == 'f'
            and np.isfinite(z).all() and np.array_equal(z[0], root['scores']),
            'Missing menu or parent logits changed')
    return z


@torch.inference_mode()
def replay(path, seed, roots, arms, slot, nets):
    exe = original.source.EXE
    tape.checked(exe, tape.ACTOR)
    n = len(roots)
    config = dict(version=2, parallel=n, maxSteps=POLICY_LIMIT, seed=seed)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    forward = [Forward(net, None, 2*n, optimized=True) for net in nets]
    scores = [None]*n
    sims = [Manual(path, exe, shadow=True) for _ in arms]
    last = max(root['tick'] for root in roots if root)
    with ExitStack() as stack:
        drivers = [stack.enter_context(sim([], config, jobs, None)) for sim in sims]
        tick = 0
        while any(d.remaining[0] for d in drivers):
            batches = []
            for k, driver in enumerate(drivers):
                frame = driver.receive(0) if driver.remaining[0] else dict(results=[], batch=[])
                for end in frame['results']:
                    require(end == arms[k]['ends'][end['i']], 'Changed ending')
                batches.append({item['i']: item for item in frame['batch']})
            if tick <= last:
                tape.matched(roots, tick, batches)
                batch = [dict(item, i=k*n+i) for k, rows in enumerate(batches)
                         for i, item in rows.items() if not k or scores[i] is not None]
                logits = [f.step(batch, bf16=False)[0].numpy() for f in forward]
                for j, (i, item) in enumerate(batches[0].items()):
                    if scores[i] is not None:
                        continue
                    width = int.from_bytes(item['row'][2:4], 'little')
                    state = original.row_state(item)
                    if not original.root_index(slot, i, state, width):
                        continue
                    root = roots[i]
                    require(root and item['side'] == 'runner' and root['turn'] == state[2]
                            and root['tick'] == tick and root['digest'] == drivers[0].hashes[i].hexdigest()
                            and len(tape.menu(np.frombuffer(item['row'], dtype='<i2'))) == width,
                            'Unexpected fork')
                    rows = [z[j, :width].tolist() for z in logits]
                    check_scores(rows, root)
                    scores[i] = rows
                    for f in forward:
                        h = f._history
                        h[2*(n+i):2*(n+i+1)].copy_(h[2*i:2*i+2])
            for k, d in enumerate(drivers):
                if d.pending:
                    d.send(0, [arms[k]['trace'][i][tick] for i, _ in d.pending])
            tick += 1
            if tick % 75 == 0 and tick <= last:
                print(slot, tick, last, sum(map(bool, scores)), flush=True)
    for sim, arm in zip(sims, arms, strict=True):
        require(sim.trace == arm['trace'] and sim.digests == arm['digests'], 'Changed audited tape')
    tape.checked(exe, tape.ACTOR)
    require(all(bool(r) == bool(s) for r, s in zip(roots, scores, strict=True)), 'Missed a menu')
    return scores


def record(folder, slot):
    return dict(slot=slot, source=tape.PINS[slot], model=pairs.MODEL, actor=tape.ACTOR,
                weights=[pin for _, pin in observers(folder, slot)], games=list(AGES))


def artifact(folder, slot):
    return folder/f'opening-shift-e1298-{slot}.json'


def capture(slot):
    folder = Path('.neural').absolute()
    require(folder.resolve(strict=True) == folder and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and not torch.cuda.is_available() and os.environ.get('TRACE7_WIRE_LISTS', '0') != '1',
            'Expected local CPU replay')
    torch.set_num_threads(3)
    torch.use_deterministic_algorithms(True)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    path = artifact(folder, slot)
    require(not os.path.lexists(path), 'Output already exists')
    inputs = tape.tapes(folder, slot, False)
    scores = replay(*inputs, slot, policies(folder, slot))
    original.save(path, dict(**record(folder, slot), scores=scores))
    print(slot, sum(map(bool, scores)), sha256(path.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int, choices=range(4))
    capture(cli.parse_args().slot)
