"""E519. Compare PPO batch composition and ordering on both real passes of E510 and E516.

Run from game/ with the CPU training Python and the E509 Windows binary.
Only the first update of each learner is used. Every accepted game, including
the two practice deals, contributes to the schedule. Do not optimize weights."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
from struct import Struct
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from update_transfer import inputs


def collect(job, exe, root):
    """Read only authenticated training archives. Each row is one visible decision, including forced rows."""
    from native_replay import replay

    records = inputs(job, root)
    head = Struct('<8h')
    for lane in range(2):
        stem = f'lane{lane}/0000'
        result = []
        with TemporaryDirectory(dir=root) as temp:
            path = Path(temp)/'0000.json'
            for suffix in ('.json', '.choices.json', '.audit.json'):
                path.with_suffix(suffix).write_bytes(records[stem+suffix])

            def capture(batch):
                for item in batch:
                    width, choices, choice, target, side, _, _, phase = head.unpack_from(item['row'])
                    if choice != -1 or target or side not in (0, 1) or item['side'] != ('corp', 'runner')[side]:
                        raise ValueError('Unexpected visible label or seat')
                    result.append((item['i'], side, width, choices, phase))

            proof = replay(path, exe, observe=capture)
            require(proof['complete'] == 432 and not proof['recovered'] and proof['rows'] == len(result),
                    'Expected 432 verified games')
        marker = json.loads(records[stem+'.ready.json'])
        yield np.asarray(result, dtype=np.int32), marker


def unpack(rows, marker):
    """Keep order within games. Recreate the game's Corp sequence before its Runner sequence."""
    from learning import batches
    args = marker['identity']['args']
    require(all(args[args.index('--'+k)+1] == v for k, v in [('length', '16'), ('batch', '1024'), ('epochs', '2')]),
            'Unexpected training settings')
    rng = np.random.default_rng(int(args[args.index('--seed')+1]))
    data = [SimpleNamespace(rows=[], game=i // 2) for i in range(864)]
    for game, side, board, menu, phase in rows.tolist():
        data[2*game + side].rows.append((board, menu, -1, 0, side, 0, 0, phase))
    require(all(seq.rows for seq in data), 'Empty trajectory')
    passes = [item['ppo'] for item in marker['log'] if 'ppo' in item]
    require(len(passes) == 2, 'Incorrect pass count')
    for ref in passes:
        groups = list(batches(data, 16, 1024, rng, bucket=True))
        yield groups, ref
    require(rng.bit_generator.state == marker['shuffle'], 'Wrong shuffle state after second pass')


def features(groups):
    data = {}
    for group in groups:
        for pair in group:
            seq, start = pair
            part = seq.rows[start:start+16]
            board, menu = zip(*[r[:2] for r in part])
            seat = part[0][4]
            active = sum(c > 1 for c in menu)
            data[id(pair)] = (seq.game, seat, active, seat*active, len(part),
                              max(board), max(menu), sum(board), sum(menu))
    return data


def summarize(original, info, ref, method):
    import collections
    from time import perf_counter
    from seat_balance import balance
    from seat_order import reorder

    groups = original
    ordered = method in ('order', 'local', 'interleave')
    begin = perf_counter()
    if method == 'balance':
        groups = balance(groups)
    if method == 'order':
        groups = reorder(groups)
    if method == 'interleave':
        groups = reorder(groups, interleave=True)
    if method == 'local':
        groups = [g for i in range(0, len(original), 16) for g in reorder(original[i:i+16])]
    elapsed = perf_counter() - begin
    require(len(groups) == len(original) and len(groups) > 1, 'Changed batch count')
    tags = [id(block) for g in groups for block in g]
    require(len(tags) == len(info) and set(tags) == info.keys(), 'Lost or repeated block')
    if len(original[-1]) < 64:
        require(list(map(id, groups[-1])) == list(map(id, original[-1])), 'Changed partial tail')
    rows = np.array([info[i] for i in tags])
    begin = np.arange(0, len(rows), 64)
    count = np.minimum(64, len(rows) - begin)
    require(list(map(len, groups)) == count.tolist(), 'Repartitioned batches')
    maxima = np.maximum.reduceat(rows[:, 5:7], begin, axis=0)
    if ordered:
        require(collections.Counter(map(id, groups)) == collections.Counter(map(id, original)),
                'Reordered individual blocks')
    else:
        shape = [tuple(max(info[id(b)][j] for b in group) for j in (5, 6)) for group in original]
        require(np.array_equal(maxima, shape), 'Changed shape')
    used = rows[:, [4, 7, 8]].sum(axis=0)
    padded = np.column_stack((count*16, count[:, None]*16*maxima)).sum(axis=0)
    for i, key in enumerate(('steps', 'board', 'actions')):
        target = ref['padding'][key]
        require((used[i], padded[i]) == (target['live'], target['allocated']), 'Changed '+key+' allocation')
    totals = np.add.reduceat(rows[:, 1:5], begin, axis=0)
    require(totals[:, 1].sum() == ref['choices'] and totals[:, 3].sum() == ref['steps'], 'Missing decisions')
    full = totals[count == 64]
    require(np.all(full[:, 1] > 0), 'Full batch has no actor moves')
    share = full[:, 2].sum() / full[:, 1].sum()
    def rolling(n):
        smooth = np.ones(n)
        p = np.convolve(full[:, 2], smooth, 'valid') / np.convolve(full[:, 1], smooth, 'valid')
        return float(100*np.sqrt(np.mean((p-share)**2)))
    unique = [len(set(rows[i:i+64, 0])) for i in begin[count == 64]]

    # Fractional Runner exposure after each full step. A moving average
    # with decay .9 is a time scale diagnostic only, not an Adam gradient.
    fractions = full[:, 2] / full[:, 1]
    center = fractions.mean()
    smoothed = []
    value = 0.
    for fraction in fractions:
        value = .9*value + .1*(fraction-center)
        smoothed.append(value)
    deviation = (np.maximum(full[:, 0], 64-full[:, 0]) > 64*.9)
    fifth = len(full)//5
    early, late = (100*np.mean(v) for v in (deviation[:fifth], deviation[-fifth:]))
    smooth_rms = 100*np.sqrt(np.mean(np.square(smoothed)))
    steps = {id(b): i for i, g in enumerate(original) for b in g}
    distance = np.mean([abs(i-steps[id(b)]) for i, g in enumerate(groups) for b in g])
    return dict(early=early, late=late, smooth=smooth_rms, distance=distance,
                batches=len(full), elapsed_ms=elapsed*1000, choices=int(ref['choices']),
                runner=float(share), games=float(np.mean(unique)),
                one_seat=int((np.maximum(full[:, 0], 64-full[:, 0]) > 64*.9).sum()),
                voluntary=full[:, 1].tolist(), tail=int(totals[-1, 1]) if count[-1] != 64 else None,
                rms=[rolling(size) for size in (1, 4, 10, 32)],
                moved=sum(id(a) != id(b) for g, h in zip(groups, original) for a, b in zip(g, h)))


def analyze(rows, marker):
    all_passes = []
    for groups, ref in unpack(rows, marker):
        info = features(groups)
        all_passes.append({name: summarize(groups, info, ref, name)
                           for name in ('original', 'balance', 'order', 'local', 'interleave')})
    return all_passes


def aggregate(lanes):
    out = {}
    for key in ('original', 'balance', 'order', 'local', 'interleave'):
        results = [r[key] for lane in lanes for r in lane]
        n = sum(r['batches'] for r in results)
        active = np.array([x for r in results for x in r['voluntary']])
        tails = [r['tail'] for r in results if r['tail'] is not None]
        out[key] = dict(temporal={k: np.mean([r[k] for r in results]) for k in ('early', 'late', 'smooth', 'distance')},
                        batches=n, choices=sum(r['choices'] for r in results),
                        one_seat=sum(r['one_seat'] for r in results),
                        games=np.average([r['games'] for r in results], weights=[r['batches'] for r in results]),
                        rms=np.mean([r['rms'] for r in results], axis=0).tolist(),
                        tails=tails, active=np.percentile(active, [0, 5, 50, 95, 100]).tolist(),
                        median_ms=np.median([r['elapsed_ms'] for r in results]),
                        moved=sum(r['moved'] for r in results))
    return out


def dry_order(rows, marker, ordered):
    """E521. Exercise both schedule receipts on real batches, without applying gradients."""
    from copy import deepcopy
    import order_overlay

    logs = [deepcopy(marker['log']) for _ in range(2)]
    result = dict(batches=0, moved=0, choices=0)
    for epoch, (groups, ref) in enumerate(unpack(rows, marker)):
        by_seat = {s.game*2+int(s.rows[0][4]): s for group in groups for s, _ in group}
        sequences = [by_seat[i] for i in range(864)]
        proofs = []
        for i, log in enumerate(logs):
            schedule = order_overlay.Pass(sequences, groups, bool(i), epoch)
            for group in schedule.groups:
                schedule.observe(group)
            proof = schedule.finish(ref)
            log[-3+epoch]['ppo']['seat_order'] = proof
            proofs.append(proof)
        a, b = proofs
        require(a['used_sha256'] == b['baseline_sha256'] and a['interleaved_sha256'] == b['used_sha256']
                and a['used_sha256'] != b['used_sha256'] and a['membership_sha256'] == b['membership_sha256']
                and a['moved'] == b['moved'], 'Unmatched schedules on archived rows')
        for key in result:
            result[key] += b[key]
    if ordered:
        # Only E428 already had ordered GPU coverage receipts.
        require(order_overlay.check(logs[0], False, games=432) == order_overlay.check(logs[1], True, games=432),
                'Wrong opening commitments')
    return result


def study(exe, dry=False):
    require(sha256(exe.read_bytes()).hexdigest() ==
            '6a782369f8063b4752c4b1abb6be57384061e376b85d322647a0a10256bead72', 'Expected E509')
    report = {}
    for name in ('ppo-428', 'curve'):
        lanes = []
        for suffix in ('a', 'b'):
            job = name+'-'+suffix
            for rows, marker in collect(job, exe, Path('.neural')):
                lanes.append(dry_order(rows, marker, name == 'ppo-428') if dry else analyze(rows, marker))
        require(len(lanes) == 4, 'Incomplete training lanes')
        report[name] = {k: sum(lane[k] for lane in lanes) for k in lanes[0]} if dry else aggregate(lanes)
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--dry-order', action='store_true', help='Verify E521 batch ordering on both shuffles')
    args = parser.parse_args()
    print(json.dumps(study(args.exe, args.dry_order), indent=2, allow_nan=False))
