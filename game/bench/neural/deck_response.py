"""E947. Sensitivity of the frozen Scratch opening to an opponent's registered cards.

Use -IB with the pinned Bun and CPU scorer environment in the operator game directory.
Only the first four ordinary E900 registration rounds are used. Regenerate actual games
up to each seat's mulligan. Corp always keeps before the Runner view. No result labels.
"""
from collections import defaultdict
from functools import lru_cache
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from circuit_rule import require
import circuit_panels
from matchup_openings import SCRIPT
from opening_values import packed_rows
import stride_registration

PANEL = '690df80d79d400018e6db4aa4810347ec0d6383f9115547e43d494b725c2738d'
PROFILE = dict(forced_passes=True, live_ice=True, subroutines=True, captions=True,
               run_history=True, access_links=True, current_links=True)
SEATS = ('corp', 'runner')


def group(deck):
    cards = deck['cards']
    return deck['side'], deck['identity'], deck['format'], sum(cards.values()), len(cards)


def alternatives(decks):
    # Maximize changed physical copies without changing identity, format, size or input width.
    groups = defaultdict(list)
    for i, deck in enumerate(decks):
        groups[group(deck)].append(i)

    @lru_cache(maxsize=None)
    def choose(i):
        original = decks[i]
        def removed(j):
            replacement = decks[j]['cards']
            return sum(max(0, n-replacement.get(k, 0)) for k, n in original['cards'].items())
        j = max(groups[group(original)], key=removed)
        return j, removed(j)
    return choose


def check_swap(before, other, seat, copies):
    # The first four header words precede 48 state words and 32 words per board row.
    require(before.shape == other.shape and np.array_equal(before[:52], other[:52])
            and before[4] == seat and before[1] == 2, 'Changed state, seat or menu size')
    stop = 52+32*int(before[0])
    require(np.array_equal(before[stop:], other[stop:]), 'Changed actions or hidden labels')
    x, y = (r[52:stop].reshape(-1, 32) for r in (before, other))
    zone = 2-seat
    mask = x[:, 1] == zone
    require(np.array_equal(mask, y[:, 1] == zone) and np.array_equal(x[~mask], y[~mask])
            and np.array_equal(np.delete(x[mask], [0, 4], axis=1), np.delete(y[mask], [0, 4], axis=1)),
            'Changed a feature outside the registered card IDs and counts')
    a, b = (dict(map(tuple, rows[mask][:, [0, 4]].tolist())) for rows in (x, y))
    require(len(a) == len(b) == int(mask.sum()) and sum(a.values()) == sum(b.values())
            and sum(max(0, n-b.get(k, 0)) for k, n in a.items()) == copies,
            'Wrong registration distance')


def observe(path, pairs, seed):
    spec = dict(PROFILE, seed=seed, games=432, pairs=pairs)
    data = json.dumps(dict(spec=spec, corp=[0]*430), separators=(',', ':')).encode()
    raw = subprocess.check_output(['bun', '--no-env-file', '--no-install', path], input=data)
    return list(packed_rows(raw, 430))


def sample(path):
    data = json.loads(stride_registration.table())
    decks = data['decks']
    choose = alternatives(decks)
    samples = []
    for i, schedule in enumerate(data['registrations'][:4]):
        pairs = [[decks[j] for j in pair] for pair in schedule]
        seed = f'e947-{i}'
        base = observe(path, pairs, seed)
        fresh = observe(path, pairs, seed+'-new')
        for seat in range(2):
            swapped, distances = [], []
            for row in schedule:
                pair = list(row)
                pair[1-seat], n = choose(row[1-seat])
                swapped.append([decks[j] for j in pair])
                distances.append(n)
            alternate = observe(path, swapped, seed)
            for k in range(430):
                at = 2*k+seat
                check_swap(base[at], alternate[at], seat, distances[k])
                if distances[k]:
                    samples.append((seat, pairs[k][seat]['format'], distances[k],
                                    [base[at], alternate[at], fresh[at]]))
    return samples


def scores(net, samples, model, torch):
    outputs = []
    with torch.inference_mode():
        for lo in range(0, len(samples), 32):
            rows = [r for *_, block in samples[lo:lo+32] for r in block]
            tensors = model.batch_rows(rows, net.device, net.spec)
            hidden = torch.zeros(len(rows), model.state_width(net), device=net.device)
            logits, values, _, _ = net(*tensors, hidden, compute_belief=False)
            require(logits.shape == (len(rows), 2), 'Wrong mulligan logits')
            x = (logits[:, 0]-logits[:, 1]).double()
            outputs.append(torch.stack((x, (x/.6).sigmoid(), values.flatten().double()), 1).numpy())
    matrix = np.concatenate(outputs).reshape(len(samples), 3, 3)
    require(np.isfinite(matrix).all(), 'Non-finite output')
    return matrix


def report(matrix, samples):
    result = {}
    for seat, name in enumerate(SEATS):
        for fmt in ('standard', 'open'):
            ids = [i for i, (s, f, *_rest) in enumerate(samples) if seat == s and fmt == f]
            group = result[name+'-'+fmt] = dict(n=len(ids), copies=float(np.mean([samples[i][2] for i in ids])))
            original = matrix[:, ids, 0]
            for j, kind in enumerate(('list', 'deal'), 1):
                changed = matrix[:, ids, j]
                delta = np.abs(changed-original)
                gap = delta[:, :, 1]*100
                group[kind] = dict(mean_pp=float(gap.mean()), models_pp=gap.mean(axis=1).tolist(),
                                   p90_pp=float(np.quantile(gap, .9)),
                                   flips=int(((original[:, :, 0] > 0) != (changed[:, :, 0] > 0)).sum()),
                                   mean_logit=float(delta[:, :, 0].mean()), signed_value_abs=float(delta[:, :, 2].mean()))
    return result


def main():
    import torch
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    field = circuit_panels.study(relay=True)
    raw = (field.root/'through-240.json').read_bytes()
    require(sha256(raw).hexdigest() == PANEL, 'Changed checkpoint report')
    doc = json.loads(raw)
    require(field.reference() == doc['reference'], 'Wrong frozen engine')
    source = (field.source/circuit_panels.SOURCE).resolve()
    script = (HERE/'opening_values.ts').read_bytes().replace(b'\r\n', b'\n')
    require(sha256(script).hexdigest() == SCRIPT, 'Changed opening extractor')
    with TemporaryDirectory(dir='.neural') as tmp:
        path = Path(tmp)/'open.ts'
        uri = source.as_uri().encode()
        path.write_bytes(script.replace(b"from '../../", b"from '"+uri+b"/")
                         .replace(b"from '../rust/", b"from '"+uri+b"/bench/rust/"))
        samples = sample(path.resolve())
    root = source/'bench/neural'
    sys.path.insert(0, str(root))
    import model
    require(Path(model.__file__).resolve() == root/'model.py', 'Use the original model')
    pins, results = [], []
    for job in field.rule.SEEDS:
        for lane in field.rule.LANES:
            pin = doc['panels'][job][lane+'-240']['sha']
            payload = (field.root/'weights'/(pin+'.pt')).read_bytes()
            require(sha256(payload).hexdigest() == pin and pin not in pins, 'Changed or repeated weights')
            state = torch.load(BytesIO(payload), weights_only=True, map_location='cpu')
            require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass',
                    'Wrong learner')
            net, _ = model.load(BytesIO(payload), state['schema'], torch.device('cpu'))
            results.append(scores(net.eval(), samples, model, torch))
            pins.append(pin)
    return dict(pins=pins, panel=PANEL, registrations=stride_registration.TABLE, results=report(np.stack(results), samples))


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
