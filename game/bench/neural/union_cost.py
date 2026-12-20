"""E602. Size per-history unions for the two cross reads on verified Scratch updates.

From game/ use python -IB bench/neural/union_cost.py --exe SIM --out NEW.json.
Keep the original block shuffle, queries, moves and recurrent gradients. Each
group projects its union of sources once, then masks all but the corresponding
step's entries for each query. Count all masked attention products. This is a
forward cost model only. No timing, BF16 equivalence or gradient claims.
"""
import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from struct import Struct
import sys
import tempfile
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import ordered_learner
from ppo_capacity import KV, MACS, T, W
import update_transfer as transfer

LENGTH, BATCH = 16, 1024
GROUPS = (2, 4, 8, 16)
SIZES, MOVE = Struct('<hh'), Struct('<hhhh')
ATTENTION = 4*T*W  # score and value products in each of two cross reads


def signatures(row):
    """Exact input equivalence classes in real arithmetic, for the E428 parent."""
    b, a = SIZES.unpack_from(row)
    end = 104 + b*64
    require(b > 0 and a > 0 and len(row) == end + a*72 + b*2, 'Bad compact frame')
    # project() excludes both links. _members() sends projected pieces before
    # receiving anything. Retain the ordered incoming lists for both channels.
    base = [row[i:i+40] + row[i+44:i+64] for i in range(104, end, 64)]
    inbox = {}
    for i, item in enumerate(base):
        for channel, target in enumerate(SIZES.unpack_from(row, 104 + 64*i + 40)):
            if target:
                require(1 <= target <= b, 'Nonlocal board link')
                inbox.setdefault(target, []).append((channel, item))
    final = [None, *base]
    for target, incoming in inbox.items():
        final[target] = (base[target-1], tuple(incoming))
    # No server_context or extra relation layer in E428. A repeated pointer
    # number alone says nothing about the feature vector in that slot.
    entries = final[1:]
    for i in range(end, end + a*72, 72):
        _, kind, source, target = MOVE.unpack_from(row, i)
        require(kind > 0 and 0 <= source <= b and 0 <= target <= b, 'Nonlocal move or padding')
        entries.append((row[i:i+4] + row[i+8:i+72], final[source], final[target]))
    return entries


def widths(rows):
    """Keep the maximum multiplicity per key across steps, never across seats."""
    require(0 < len(rows) <= LENGTH, 'Expected a nonempty seat block')
    steps = []
    for row in rows:
        # A duplicated source in a single step must appear twice in softmax.
        step = {(key, k) for key, count in Counter(signatures(row)).items() for k in range(count)}
        steps.append(step)
    steps += [steps[-1]] * (LENGTH - len(steps))  # Resident repeats the final observation.
    result = {}
    for size in GROUPS:
        steps = [a | b for a, b in zip(steps[::2], steps[1::2], strict=True)]
        result[size] = tuple(map(len, steps))
    return result


def estimate(chunks, lengths, reference):
    """Pad all unions in a minibatch to its largest group. Leave other layers dense."""
    import ppo_shapes
    shapes = ppo_shapes.verify(chunks, LENGTH, reference)
    base = sum(MACS[k]*r['allocated'] for k, r in reference.items())
    slots = sum(n*(b+a) for n, b, a in shapes)
    out = {}
    for size in GROUPS:
        live = packed = peak = longest = 0
        for batch in chunks:
            group = [u for seq, start in batch for u in lengths[id(seq), start][size]]
            require(len(group)*size == len(batch)*LENGTH, 'Lost a group')
            padded = len(group)*max(group)
            live += sum(group)
            packed += padded
            longest = max(longest, max(group))
            peak = max(peak, padded)
        pair_rows = packed*size
        # One bool mask expanded over the eight queries, broadcast over heads
        # and shared by both reads. K/V outputs use BF16. Exclude input buffers,
        # scores, saved tensors and any kernel-specific copies or workspace.
        out[size] = dict(union_rows=live, allocated=packed, longest=longest,
                         kv_saving=1 - packed/slots, attention_ratio=pair_rows/slots,
                         forward_saving=((slots-packed)*KV - (pair_rows-slots)*ATTENTION)/base,
                         peak_kv_bytes=peak*4*W*2, peak_mask_bytes=peak*size*T)
    peak = max(n*(b+a) for n, b, a in shapes)
    return dict(batches=len(shapes), dense_slots=slots, dense_macs=base,
                peak_kv_bytes=peak*4*W*2, peak_mask_bytes=peak, groups=out)


def measure(files, lane, exe, path):
    from learning import batches
    from native_replay import replay
    stem = f'lane{lane}/0000'
    marker = json.loads(files[stem+'.ready.json'])
    ordered_learner.verify(marker['log'])
    args = marker['identity']['args']
    require(all(args[args.index(k)+1] == str(v) for k, v in
                [('--length', LENGTH), ('--batch', BATCH), ('--epochs', 2)]), 'Unexpected PPO settings')
    seed = int(args[args.index('--seed')+1])
    for suffix in ('.json', '.choices.json', '.audit.json'):
        path.with_suffix(suffix).write_bytes(files[stem+suffix])
    seats = {(i, s): SimpleNamespace(rows=[], pending=[]) for i in range(432) for s in ('corp', 'runner')}
    lengths = {}

    def flush(seq):
        lengths[id(seq), len(seq.rows)-len(seq.pending)] = widths(seq.pending)
        seq.pending.clear()

    def collect(frame):
        for item in frame:
            seq = seats[item['i'], item['side']]
            seq.rows.append(SIZES.unpack_from(item['row']))
            seq.pending.append(item['row'])
            if len(seq.pending) == LENGTH:
                flush(seq)

    proof = replay(path, exe, observe=collect)
    require(proof['complete'] == proof['games'] == 432 and all(seq.rows for seq in seats.values()),
            'Incomplete verified update')
    for seq in seats.values():
        if seq.pending:
            flush(seq)
    rng = np.random.default_rng(seed)
    epochs = []
    for row in marker['log'][-3:-1]:
        chunks = list(batches(list(seats.values()), LENGTH, BATCH, rng, bucket=True))
        epochs.append(estimate(chunks, lengths, row['ppo']['padding']))
    require(rng.bit_generator.state == marker['shuffle'], 'Different final shuffle state')
    return dict(lane=lane, seed=seed, games=proof['complete'], observations=proof['rows'],
                recovered=proof['recovered'], blocks=len(lengths), epochs=epochs)


def run(exe):
    import torch
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    root = Path('.neural')
    job = 'ppo-428-a'
    files = transfer.inputs(job, root)
    parent = torch.load(BytesIO(files['scratch.pt']), map_location='cpu', weights_only=True)
    require(parent['config'] == dict(width=W, depth=3, mechanics=True)
            and parent['schema']['profile'] == 'manual-compact-9-pass'
            and parent['schema']['dimensions'] == dict(state=48, board=32, actions=36),
            'Expected E428 compact 9 and direct pointers')
    with tempfile.TemporaryDirectory(dir=root) as folder:
        lanes = [measure(files, i, exe, Path(folder)/f'{i}.json') for i in range(2)]
    return dict(job=job, archive=transfer.JOBS[job], parent=transfer.PARENT,
                exe=sha256(exe.read_bytes()).hexdigest(), lanes=lanes)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require(not args.out.exists(), 'Choose a new output')
    report = run(args.exe)
    with args.out.open('x') as output:
        json.dump(report, output, indent=2, allow_nan=False)
    print(json.dumps(report, allow_nan=False))
