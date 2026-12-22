"""E1337. Directly sample one favorite and one proportional alternative.

Run stratified_fork.py SLOT from operator game/ with CUDA hidden.
--pilot uses slot zero, 24 pairs and disjoint random streams.
"""
from argparse import ArgumentParser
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
from checkpoint_window import regular, require
from circuit_gate import _adapt
import fork_race as race
import opening_credit as course
import opening_pairs as base
import opening_pairs_score as audit
from span_window import _bind

LABEL = 'E1337'
PAIRS = 'e339727a7ebec003367084c805abec3bd5aabb3e50adc6bfbe77be14087d5935'


def proposal(logits, seed):
    scores = np.asarray(logits, dtype=np.float64)
    require(scores.ndim == 1 and len(scores) > 1 and np.isfinite(scores).all(), 'Invalid legal menu')
    order = np.argsort(-scores, kind='stable')
    mass = np.exp(scores[order[1:]]-scores[order[1]])
    cdf = np.cumsum(mass)
    cdf /= cdf[-1]
    require((np.diff(cdf, prepend=0.) > 0).all(), 'Missing alternative support')
    j = int(np.searchsorted(cdf, Random(seed).random(), side='right'))
    # Retain the historical two-field interface. No uniform mixture.
    return [int(order[0]), int(order[j+1])], False


def directory(folder, slot, pilot):
    require(type(slot) is int and slot in range(4) and (not pilot or slot == 0), 'Unknown learner')
    return folder/f'stratified-e1337-{slot}-{"pilot" if pilot else "full"}'


def load(slot):
    import ascent_results as study
    import circuit_panels
    import list_gradient as actor

    field = circuit_panels.study(ascent=True)
    require(field.reference() == base.REFERENCE and base.pin(base.source.EXE) == base.source.ACTOR,
            'Changed reference or simulator')
    path = (field.source/circuit_panels.SOURCE/'bench/neural/model.py').resolve(strict=True)
    require(base.pin(path) == audit.MODEL, 'Changed model')
    spec = spec_from_file_location('e1337_model', path)
    model = module_from_spec(spec)
    spec.loader.exec_module(model)
    attempt = course.ATTEMPT.absolute()
    require(base.pin(regular(attempt/'selection.json')) == course.SELECTION
            and study.protocol().launch == course.LAUNCH, 'Wrong Ascent input')
    data, jobs, pairs = _bind(actor.sources, cache=study)(attempt, count=audit.N, slots=(slot,))
    require(data.pin == course.PARENTS and len(pairs) == audit.N and
            sha256(json.dumps(pairs, sort_keys=True).encode()).hexdigest() == PAIRS, 'Changed inputs')
    (name, lane, archive, marker, work, moves, evidence), = jobs
    spec = json.loads(work)
    require((name, lane) == ('ascent-'+'ab'[slot//2], f'lane{slot%2}')
            and spec['seed'] == f'{name}-{slot%2}/0/0' and spec['pairs'][:audit.N] == pairs,
            'Wrong learner or deal')
    raw = _bind(actor.parents, cache=study)(data)[name, lane]
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass'
            and state['config'] == dict(width=192, depth=3, mechanics=True), 'Changed parent recipe')
    net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
    stamp = dict(slot=slot, name=name, lane=lane, archive=archive, marker=marker, parent=sha256(raw).hexdigest(),
                 registration=PAIRS, launch=course.LAUNCH, parents=data.pin, model=audit.MODEL,
                 actor=base.source.ACTOR, reference=base.REFERENCE)
    return net.eval().requires_grad_(False), stamp, spec, moves, evidence


def collector(label):
    # Record the row cost of each horizon including the bootstrap row.
    old = """future.append(float(values[j]))
                replies[arm][i] = (""" + race.OLD
    new = """future.append(float(values[j]))
                            root.setdefault('ticks', [[], []])[arm].append(tick)
                replies[arm][i] = (""" + race.NEW
    play = _adapt(base.play, old, new)
    eligibility = _bind(base.root_index, target=_bind(base.target, LABEL=label))
    return _bind(play, LABEL=label, Random=race.Race, proposal=proposal, root_index=eligibility)


def code():
    return {p.name: base.pin(p) for p in (Path(__file__), Path(base.__file__), Path(race.__file__))}


def run(slot, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    folder = directory(Path('.neural').absolute(), slot, pilot)
    require(folder.parent.resolve(strict=True) == folder.parent, 'Unexpected destination')
    label, limit = (LABEL+'-pilot', 24) if pilot else (LABEL, audit.N)
    hashes = code()
    require(hashes['opening_pairs.py'] == audit.COLLECTOR, 'Different fork engine')
    play = collector(label)
    folder.mkdir()
    started = perf_counter()
    net, stamp, spec, moves, evidence = load(slot)
    spec.update(games=limit, parallel=limit, pairs=spec['pairs'][:limit])
    path = folder/'work.json'
    base.save(path, spec)
    print('loaded', slot, limit, stamp['parent'], flush=True)
    ready = perf_counter()
    with torch.inference_mode():
        options, steps = play(path, net, slot, moves, evidence, folder)
    done = perf_counter()
    print('played', options, steps, round(done-ready, 2), flush=True)
    base.verify(folder)
    require(base.pin(base.source.EXE) == base.source.ACTOR and hashes == code(), 'Changed collector')
    stamp.update(games=limit, study=label, code=hashes, files={p.name: base.pin(p) for p in folder.iterdir()})
    require(set(stamp['files']) == audit.FILES, 'Unexpected output')
    base.save(folder/'proof.json', stamp)
    print('verified', base.pin(folder/'proof.json'), round(perf_counter()-started, 2), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int, choices=range(4))
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
