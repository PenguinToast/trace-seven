"""E954. Test real versus permuted opposing lists on four E900 training streams.

Use the operator game directory, pinned Bun on PATH and CUDA hidden. Run
python -IB bench/neural/registration_capture.py STRIDE_ATTEMPT .neural/NEW.npz
Only seat-visible opening inputs reach the frozen actor. Signed outcomes are
for offline scoring. No new self-play or development games.
"""
import argparse
from collections import defaultdict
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
import actor_promotion
import circuit_panels
from circuit_rule import LANES, require
from deck_response import check_swap, group, packed_rows, SCRIPT
import published_window
import stride_registration as schedules
import stride_results as reader

ROUNDS = 48
ORDINARY = 430
COLUMNS = ('copies', 'won', 'value', 'alternative', 'keep', 'keep_alternative')


def assignment(pairs, seat, age):
    """Permute within the registration round, before inspecting openings or results."""
    groups = defaultdict(list)
    for i, pair in enumerate(pairs):
        groups[group(pair[1-seat])].append(i)
    rng = np.random.default_rng([954, age, seat])
    perm = list(range(len(pairs)))
    for ids in groups.values():
        # A cycle preserves multiplicities and never maps a slot to itself
        # unless it is alone in its group. Equivalent registrations can recur.
        rng.shuffle(ids)
        for a, b in zip(ids, ids[1:]+ids[:1], strict=True):
            perm[a] = b
    require(sorted(perm) == list(range(len(pairs))), 'Incomplete deck permutation')
    return perm


def swap(row, donor, seat, original, replacement):
    """The donor supplies only opposing registration IDs and counts."""
    require(group(original) == group(replacement), 'Incompatible substitution')
    changed = row.copy()
    def board(r):
        return r[52:52+32*int(r[0])].reshape(-1, 32)
    dst, src = board(changed), board(donor)
    dest, source = dst[:, 1] == 2-seat, src[:, 1] == 2-seat
    require(donor[4] == seat and dest.sum() == source.sum() == len(original['cards']),
            'Changed seat or registration width')
    for field in (0, 4):
        dst[dest, field] = src[source, field]
    copies = sum(max(0, n-replacement['cards'].get(k, 0)) for k, n in original['cards'].items())
    check_swap(row, changed, seat, copies)
    return changed, copies


def arrays(rows, pairs, age):
    require(len(rows) == 2*len(pairs), 'Missing opening')
    alternate = [None]*len(rows)
    distances = np.zeros(len(rows))
    for seat in (0, 1):
        for i, j in enumerate(assignment(pairs, seat, age)):
            alternate[2*i+seat], distances[2*i+seat] = swap(
                rows[2*i+seat], rows[2*j+seat], seat, pairs[i][1-seat], pairs[j][1-seat])
    return alternate, distances


def captures(attempt, *, opening_moves=False):
    jobs, course, scripts = reader._inputs(attempt)
    entries = []
    seeds = set()
    for job in jobs:
        name = job['name']
        files, window, archive = published_window.read(attempt, job)
        reader._review(files, window, job, course, scripts)
        require(window['count'] >= 2*ROUNDS, 'Incomplete E900 prefix')
        for slot, lane in enumerate(LANES):
            work = files.pop(lane+'-workload.json')
            require(sha256(work).hexdigest() == schedules.WORKLOADS[f'{name}-{slot}'], 'Wrong schedule')
            points = []
            for i, spec in enumerate(json.loads(work)['rounds'][:ROUNDS]):
                stem = f'{lane}/{i:04d}'
                marker = window['markers'][stem]
                data, choices, checked, _ = actor_promotion.inputs(
                    name, stem, marker, files, spec, gates=reader.worker.CROSSOVER)
                require(spec['seed'] not in seeds, 'Repeated chance stream')
                seeds.add(spec['seed'])
                first = [line[0] for line in choices[:ORDINARY]]
                require(all(type(x) is int and x in (0, 1) for x in first), 'Unexpected Corp move')
                if opening_moves:
                    first = [line[:2] for line in choices[:ORDINARY]]
                labels = [int(row['winner'] == side) for row in checked[:ORDINARY] for side in ('corp', 'runner')]
                points.append((data, first, labels, marker))
            proof = dict(job=name, lane=lane, archive=archive, parent=course.parents[name][lane]['checkpoint'],
                         markers=[p[-1] for p in points])
            entries.append((proof, points))
        del files
    require(len(seeds) == ROUNDS*4 and len({p['parent'] for p, _ in entries}) == 4
            and len({m for p, _ in entries for m in p['markers']}) == 4*ROUNDS, 'Repeated markers or parents')
    return entries


def forward(model, net, rows):
    import torch
    result = []
    with torch.inference_mode():
        for i in range(0, len(rows), 128):
            part = rows[i:i+128]
            tensors = model.batch_rows(part, net.device, net.spec)
            hidden = torch.zeros(len(part), model.state_width(net))
            logits, values, _, _ = net(*tensors, hidden, compute_belief=False)
            require(logits.shape == (len(part), 2), 'Expected keep and mulligan')
            keep = (logits.double()/.6).softmax(-1)[:, 0]
            result.append(torch.stack(((values.double().flatten()+1)/2, keep), 1).numpy())
    return np.concatenate(result)


def measure(model, net, script, pairs, age, point):
    data, first, labels, _ = point
    spec = json.loads(data)
    require(spec['pairs'][:ORDINARY] == pairs and all(
        deck['format'] == ('standard' if i < 161 else 'open') for i, pair in enumerate(pairs) for deck in pair),
        'Changed registration table')
    payload = json.dumps(dict(spec=spec, corp=first), separators=(',', ':')).encode()
    raw = subprocess.check_output(['bun', '--no-env-file', '--no-install', script], input=payload)
    rows = list(packed_rows(raw, ORDINARY))
    other, distance = arrays(rows, pairs, age)
    # Separate calls keep all menu shapes and batch positions identical.
    true, altered = (forward(model, net, batch) for batch in (rows, other))
    require(np.isfinite([true, altered]).all() and np.array_equal(true[distance == 0], altered[distance == 0]),
            'Unchanged registration changed predictions')
    return np.column_stack((distance, labels, true[:, 0], altered[:, 0], true[:, 1],
                            altered[:, 1])).reshape(ORDINARY, 2, len(COLUMNS))


def run(attempt, out, *, cross=False):
    import torch
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(2)
    field = circuit_panels.study(stride=True)
    require(attempt.parent == field.plan.TARGET.absolute() and attempt.resolve(strict=True) == attempt
            and out.parent == Path('.neural').resolve(strict=True) and out.suffix == '.npz' and not out.exists(),
            'Expected E900 attempt and unused private capture')
    ref = field.reference()
    source = (field.source/circuit_panels.SOURCE).resolve()
    script = (HERE/'opening_values.ts').read_bytes().replace(b'\r\n', b'\n')
    require(sha256(script).hexdigest() == SCRIPT, 'Changed opening extractor')
    table = json.loads(schedules.table())
    pairs = [[[table['decks'][i] for i in pair] for pair in r[:ORDINARY]]
             for r in table['registrations'][:ROUNDS]]
    entries = captures(attempt)
    print('Checked', len(entries)*ROUNDS, 'accepted updates', flush=True)
    root = source/'bench/neural'
    sys.path.insert(0, str(root))
    import model
    require(Path(model.__file__).resolve() == root/'model.py', 'Use the frozen model')
    scores = []
    with TemporaryDirectory(dir='.neural') as tmp:
        path = (Path(tmp)/'open.ts').resolve()
        uri = source.as_uri().encode()
        path.write_bytes(script.replace(b"from '../../", b"from '"+uri+b"/")
                         .replace(b"from '../rust/", b"from '"+uri+b"/bench/rust/"))
        for slot, (proof, points) in enumerate(entries):
            # E956 changes the initial network only. The deal, acting seat,
            # original assignment of lists, and foil permutation stay fixed.
            pin = entries[slot ^ int(cross)][0]['parent']
            raw = (field.root/'weights'/(pin+'.pt')).read_bytes()
            require(sha256(raw).hexdigest() == pin, 'Wrong starting weights')
            state = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
            require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass',
                    'Wrong learner')
            net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
            net.eval()
            block = []
            for age, point in enumerate(points):
                block.append(measure(model, net, path, pairs[age], age, point))
                if age == 0 or (age+1) % 8 == 0:
                    print(proof['job'], proof['lane'], age+1, flush=True)
            scores.append(block)
    require(field.reference() == ref, 'Changed reference during experiment')
    with out.open('xb') as f:
        np.savez_compressed(f, columns=COLUMNS, scores=np.asarray(scores), reference=ref, table=schedules.TABLE,
                            models=[entries[i ^ int(cross)][0]['parent'] for i in range(4)],
                            receipts=json.dumps([p for p, _ in entries], sort_keys=True))
    print(out.name, sha256(out.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('out', type=Path)
    cli.add_argument('--cross', action='store_true', help='E956. Apply the sibling network to each opening')
    args = cli.parse_args()
    run(args.attempt.absolute(), args.out.absolute(), cross=args.cross)
