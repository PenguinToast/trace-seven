"""E437. Measure changes in E398 policy weights, without unpickling checkpoints.

From game/: python -B bench/neural/policy_drift.py [--root .neural] [--json]
Only the CPU and NumPy are needed. No games, labels, evaluation scores, optimizer
slots or auxiliary heads enter the measurements. Directions are differences of
parameter vectors, not the vectors themselves. Shared ancestry matters here.
"""
import argparse
from io import BytesIO
from itertools import combinations
import json
from math import prod, sqrt
from pathlib import Path
import pickletools
import sys
from zipfile import ZIP_STORED, ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import snapshot_delta as archive
from turnover import PARENT, SOURCES


SOURCE = 'cloud-curve-e398'
# E422 endpoint digests in lane order. Every intermediate is bound by the
# enclosing compressed SHA-256 in turnover.SOURCES.
ENDPOINTS = {
    'curve-a': {541: 'a0a3e78190eeccc4bf1e8c2417210045dca79071d6590d907e1e66384f87c3dc',
                547: 'fdf2fa6199adca7fe11276f99a5f0c4604e00d97d563ad0f1ef44ea18c798caa'},
    'curve-b': {557: '58424dff544d49f25be46c05dfa2e9789becb49be69199aa3dcb4812b217a102',
                563: 'e6856a3263a4d006b0b8dc0898d069e060f8e354d76d2cd64779ab04c6178e5c'},
}
CATALOG = '4a6b3482f53c9fe386bfa635c3201da5fc021cc2ab510b926257008ef9ef3a2c'
# Ordered (name, shape, storage id, storage length, offset) of all 104 tensors
# in the verified parent. The four GRU views share storage 62.
LAYOUT = 'ef81f9b70e37127af0627ecfa358e6f1ad50bf8acc25c978a27cb478b22173e5'
SKIP = ('value.', 'belief.', 'effects.')


def model_layout(raw, step):
    """Inspect protocol-2 opcodes. Resolve literal strings only, never execute a reduction."""
    ops, memo = [], {}
    for op, value, _ in pickletools.genops(raw):
        if op.name in ('BINPUT', 'LONG_BINPUT'):
            memo[value] = ops[-1]
        elif op.name in ('BINGET', 'LONG_BINGET'):
            item = memo[value]
            ops.append(item if item[0] in ('BINUNICODE', 'GLOBAL') else ('REF', None))
        else:
            ops.append((op.name, value))
    require(ops[0] == ('PROTO', 2) and ops[-1][0] == 'STOP' and len(ops) < 20000,
            'Unknown checkpoint protocol')
    require(('BINUNICODE', CATALOG) in ops and ('BINUNICODE', 'manual-compact-9-pass') in ops
            and ops[ops.index(('BINUNICODE', 'teacher_free'))+1][0] == 'NEWTRUE',
            'Unexpected catalogue, profile or ancestry')
    if step:
        require(ops[ops.index(('BINUNICODE', 'games'))+1][1] == step*432, 'Changed game count')

    j = ops.index(('BINUNICODE', 'queries'))
    require(ops[j-5] == ('BINUNICODE', 'model'), 'Missing model block')
    layout = []
    while ops[j][0] == 'BINUNICODE':
        name = ops[j][1]
        require(ops[j+1:j+6] == [('GLOBAL', 'torch._utils _rebuild_tensor_v2'), ('MARK', None),
                ('MARK', None), ('BINUNICODE', 'storage'), ('GLOBAL', 'torch FloatStorage')]
                and ops[j+7][1] in ('cpu', 'cuda:0', 'cuda:1') and ops[j+10][0] == 'BINPERSID',
                'Expected FP32 storage')
        storage, size, offset = int(ops[j+6][1]), ops[j+8][1], ops[j+11][1]
        j += 12
        rank = 1 if ops[j+1][0] == 'TUPLE1' else 2
        shape = tuple(v for _, v in ops[j:j+rank])
        stride = tuple(v for _, v in ops[j+rank+1:j+2*rank+1])
        require(ops[j+rank][0] == ops[j+2*rank+1][0] == 'TUPLE'+str(rank)
                and stride == shape[1:]+(1,) and 0 <= offset <= size-prod(shape), 'Invalid tensor view')
        j += 2*rank+2
        require(ops[j:j+6] == [('NEWFALSE', None), ('GLOBAL', 'collections OrderedDict'), ('EMPTY_TUPLE', None),
                                ('REDUCE', None), ('TUPLE', None), ('REDUCE', None)], 'Unexpected tensor metadata')
        j += 6
        layout.append((name, shape, storage, size, offset))
    require(ops[j][0] == 'SETITEMS' and digest(json.dumps(layout, separators=(',', ':')).encode()) == LAYOUT,
            'Changed parameter names, shapes or storage')
    return layout


def tensors(z, prefix, layout):
    result, buffers = {}, {}
    for name, shape, storage, size, offset in layout:
        if name.startswith(SKIP):
            continue
        key = prefix+'data/'+str(storage)
        require(z.getinfo(key).file_size == size*4, 'Unexpected storage size')
        if storage not in buffers:
            buffers[storage] = np.frombuffer(z.read(key), dtype='<f4')
        values = buffers[storage][offset:offset+prod(shape)].reshape(shape)
        require(np.isfinite(values).all(), 'Nonfinite policy weights')
        result[name] = values
    return result


def policy(data, step):
    """Read only the policy path from an archive member already bound to its source."""
    with ZipFile(BytesIO(data)) as z:
        names = z.namelist()
        require(len(set(names)) == len(names) <= 512 and all(x.compress_type == ZIP_STORED for x in z.infolist())
                and sum(x.file_size for x in z.infolist()) <= 32 << 20, 'Unexpected checkpoint ZIP')
        key, = [k for k in names if k.endswith('/data.pkl')]
        prefix = key.removesuffix('data.pkl')
        require(z.getinfo(key).file_size < 256 << 10 and z.read(prefix+'byteorder') == b'little',
                'Unexpected metadata size or byte order')
        return tensors(z, prefix, model_layout(z.read(key), step))


def checkpoints(root, name):
    """Verify the compressed bytes before reading any member. Never extract a file."""
    path, = (root/SOURCE).glob('attempt-*/'+name+'.tar.gz')
    prefix = '.neural/'+name+'/'
    expected = {prefix+'scratch.pt': (None, 0)}
    for lane, seed in enumerate(ENDPOINTS[name]):
        expected.update({f'{prefix}lane{lane}/{i:04d}.pt': (seed, i+1) for i in range(40)})
    source, seen = {}, set()
    with archive._input(path, source=source) as stream:
        require(source['source_sha256'] == SOURCES[SOURCE][name], 'Wrong E398 archive')
        while True:
            block = archive._read(stream, 512)
            if block == bytes(512):
                tail = stream.read(10241)
                require(512 <= len(tail) <= 10240 and not any(tail) and not expected, 'Bad trailer or missing weights')
                break
            entry, _ = archive._header(stream, block)
            require(entry.name not in seen and len(seen) < 2048 and entry.size <= 64 << 20
                    and stream.tell()+entry.size <= 3072 << 20, 'Duplicate or oversized member')
            seen.add(entry.name)
            if entry.name.endswith('.pt'):
                require(entry.name in expected, 'Unexpected checkpoint')
                seed, step = expected.pop(entry.name)
                data = archive._read(stream, entry.size)
                if step in (0, 40):
                    pin = PARENT if step == 0 else ENDPOINTS[name][seed]
                    require(digest(data) == pin, 'Changed policy boundary')
                yield seed, step, policy(data, step)
                del data
            else:
                archive._copy(stream, entry.size)
            require(not any(archive._read(stream, -entry.size % 512)), 'Bad padding')


def norm(x):
    return sqrt(np.einsum('i,i->', x, x, dtype=np.float64))


def cosine(x, y):
    scale = norm(x)*norm(y)
    require(scale > 0, 'Zero displacement has no direction')
    return float(np.einsum('i,i->', x, y, dtype=np.float64))/scale


def gather(records, seeds):
    """Keep six boundaries and one tail sum per stream. Each scan reads 81 checkpoints."""
    latest, previous, sums, points = {}, {}, {}, {}
    group = dict(length=[], adjacent_cos=[], matched_step_cos=[])
    for seed, step, weights in records:
        x = np.concatenate([v.ravel() for v in weights.values()])
        if seed is None:
            require(not points and step == 0, 'Missing or repeated starting weights')
            cuts = np.cumsum([0]+[v.size for v in weights.values()])
            for key in seeds:
                latest[key] = x
                sums[key] = np.zeros_like(x, dtype=np.float64)
                points[key] = {0: x}
            continue
        require(seed in latest and step == len(group['length'])//2+1 and seed == seeds[len(group['length']) % 2],
                'Unpaired or reordered training step')
        delta = x-latest[seed]
        group['length'].append(norm(delta))
        if step > 1:
            group['adjacent_cos'].append(cosine(previous[seed], delta))
        if seed == seeds[1]:
            group['matched_step_cos'].append(cosine(previous[seeds[0]], delta))
        previous[seed], latest[seed] = delta, x
        if step % 8 == 0:
            points[seed][step] = x
        if step > 32:
            sums[seed] += x
        if step == 40:
            points[seed]['tail8'] = (sums[seed]/8).astype(np.float32)
    require(len(group['length']) == 80, 'Missing training steps')
    return list(points.values()), group, cuts


def compare(points, region=slice(None)):
    """Angle and spread of displacements from the same starting weights."""
    result = {}
    for a, b in ((0, 16), (0, 40), (16, 40), (32, 40), (0, 'tail8'), ('tail8', 40)):
        changes = [(p[b][region]-p[a][region]).astype(np.float64) for p in points]
        center = sum(changes)/len(changes)
        result[f'{a}-{b}'] = dict(length=[norm(x) for x in changes], center_length=norm(center),
                                  pair_cos=[cosine(x, y) for x, y in combinations(changes, 2)],
                                  rms_spread=sqrt(np.mean([norm(x-center)**2 for x in changes])))
    result['pair_distance40'] = [norm(p[40][region]-q[40][region]) for p, q in combinations(points, 2)]
    result['successive_eight_cos'] = [[cosine(p[t][region]-p[t-8][region], p[t+8][region]-p[t][region])
                                       for t in (8, 16, 24, 32)] for p in points]
    return result


def report(root):
    points, groups, seeds = [], [], []
    for name, endpoints in ENDPOINTS.items():
        lanes, group, cuts = gather(checkpoints(root, name), list(endpoints))
        points.extend(lanes)
        groups.append(group)
        seeds.extend(endpoints)
    series = {k: np.concatenate([np.reshape(g[k], (-1, 1 if k == 'matched_step_cos' else 2))
                                 for g in groups], axis=1) for k in groups[0]}
    # The layout hash fixes these contiguous parameter ranges, including the shared context.
    bounds = dict(inputs=(0, 20), blocks=(20, 62), gru=(62, 66), readout=(66, 86), policy=(86, 92))
    ranges = {k: slice(cuts[i], cuts[j]) for k, (i, j) in bounds.items()}
    return dict(seeds=seeds, pairs=list(combinations(seeds, 2)), parameters=int(cuts[-1]),
                first_last_eight={k: [float(v[:8].mean()), float(v[-8:].mean())] for k, v in series.items()},
                steps={k: v.tolist() for k, v in series.items()},
                groups={k: compare(points, region) for k, region in dict(all=slice(None), **ranges).items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    data = report(args.root)
    if args.json:
        print(json.dumps(data, indent=2, allow_nan=False))
    else:
        print('Policy parameters', data['parameters'], 'seeds', data['seeds'])
        for key, (first, last) in data['first_last_eight'].items():
            print(f'{key:18} first eight {first:.4f}   last eight {last:.4f}')
        for key, window in data['groups']['all'].items():
            if isinstance(window, dict):
                print(f"{key:10} length {np.mean(window['length']):.4f}   "
                      f"cross-seed cosine {np.mean(window['pair_cos']):.4f}   spread {window['rms_spread']:.4f}")
