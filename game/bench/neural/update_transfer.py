"""E510. Replay each Scratch parent's updates on their own and their sibling's first games.

From game/ run python -B bench/neural/update_transfer.py JOB --exe EXE --out NEW.npz
Use CPU FP32 and verified development training archives. The simulator replays
all games, but optionally score only a deterministic subset of complete histories.
Only scores from before a move and its same-seat forecasts enter the analysis.
The original behavior was BF16, so the score estimates are approximate.
"""
import argparse
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
import tempfile
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from turnover import ORDERED, PARENT, SOURCES

JOBS = {**SOURCES['cloud-curve-e398'], **ORDERED}
FIELDS = ('game', 'seat', 'count', 'phase', 'win', 'value', 'prob',
          'same', 'other', 'var_same', 'var_other', 'cov', 'kl_same', 'kl_other')


def inputs(job, root):
    """Authenticate the entire immutable archive before reading a checkpoint."""
    folder = 'cloud-ordered-curve-e428' if job in ORDERED else 'cloud-curve-e398'
    path, = (root / folder).glob('attempt-*/' + job + '.tar.gz')
    prefix = '.neural/' + job + '/'
    needed = {'scratch.pt'} | {f'lane{i}/0000{s}' for i in range(2) for s in
                               ('.pt', '.json', '.ready.json', '.choices.json', '.audit.json')}
    files = {}
    with path.open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest() == JOBS[job], 'Unrecognized training archive')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r|gz', bufsize=1 << 20) as tar:
            for entry in tar:
                if not entry.name.startswith(prefix):
                    continue
                key = entry.name[len(prefix):]
                if key in needed:
                    require(entry.isreg() and not entry.issparse() and 0 < entry.size < 64 << 20,
                            'Invalid training file')
                    files[key] = tar.extractfile(entry).read()
                    needed.remove(key)
                if not needed:
                    break
    require(not needed and sha256(files['scratch.pt']).hexdigest() == PARENT, 'Missing files or wrong parent')
    seeds = []
    for side in (0, 1):
        stem = f'lane{side}/0000'
        marker = json.loads(files[stem+'.ready.json'])
        spec = json.loads(files[stem+'.json'])
        require(marker['identity']['initial'] == PARENT and marker['log'][2]['iteration'] == 0
                and marker['log'][2]['teacher_free'] is True and marker['log'][0]['verified'] == 432
                and spec['games'] == len(spec['pairs']) == 432 and spec['current_links'] and spec['forced_passes']
                and all(marker['files'][s] == sha256(files[stem+s]).hexdigest()
                        for s in ('.json', '.choices.json', '.audit.json', '.pt')), 'Unverified update')
        seeds.append(spec['seed'])
    require(seeds[0] != seeds[1], 'Expected distinct schedules')
    return files


def tangent(logits, counts, choices):
    """Centered directional score for a move and Fisher geometry on that menu.

    Direction is the child's full pre-softmax logit change on the same
    prefix. The derivative is taken at the parent, not at the child.
    """
    a = np.asarray(logits, dtype=np.float64)
    counts, choices = map(np.asarray, (counts, choices))
    require(a.ndim == 3 and a.shape[0] == 3 and counts.shape == choices.shape == (a.shape[1],)
            and counts.dtype.kind == choices.dtype.kind == 'i' and (counts <= a.shape[2]).all()
            and (choices >= 0).all() and (choices < counts).all(), 'Invalid scored menus')
    legal = np.arange(a.shape[2]) < counts[:, None]
    require(np.isfinite(a[:, legal]).all() and np.isneginf(a[:, ~legal]).all(), 'Invalid logits or padding')
    logp = a - np.logaddexp.reduce(a, axis=2, keepdims=True)
    p = np.exp(logp[0])
    clean = np.where(legal, logp, 0.)
    change = clean[1:] - clean[0]
    kl = -(p * change).sum(2)
    centered = change + kl[:, :, None]
    variance = (p * centered**2).sum(2)
    cov = (p * centered[0] * centered[1]).sum(1)
    i = np.arange(len(counts))
    return np.stack((p[i, choices], *centered[:, i, choices], *variance, cov, *kl), axis=1)


def capture(files, exe, folder, lane, nets, stride):
    from native_forward import Forward
    from native_replay import replay
    path = folder / f'{lane}.json'
    for suffix in ('.json', '.choices.json', '.audit.json'):
        path.with_suffix(suffix).write_bytes(files[f'lane{lane}/0000'+suffix])
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    records = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    outcome = np.array([1 if v['winner'] == 'corp' else -1 for v in records])
    players = [Forward(nets[i], None, 432, optimized=True) for i in (0, 1+lane, 2-lane)]
    positions = np.zeros(432, dtype=int)
    keep = np.arange(430)[::stride]  # last two registrations are lessons
    include = np.zeros(432, dtype=bool)
    include[keep] = True
    rows = []
    start = perf_counter()

    def observe(batch):
        batch = [x for x in batch if include[x['i']]]
        if not batch:
            return
        ids = np.array([x['i'] for x in batch])
        header = np.array([np.frombuffer(x['row'], dtype='<i2', count=8) for x in batch])
        require((header[:, 2:4] == [-1, 0]).all() and len(np.unique(ids)) == len(batch)
                and [('corp', 'runner')[s] for s in header[:, 4]] == [x['side'] for x in batch],
                'Wrong seat, duplicate game or visible label')
        scores = [player.step(batch, bf16=False) for player in players]
        picked = np.array([choices[i][positions[i]] for i in ids])
        positions[ids] += 1
        seat, counts, phase = header[:, 4], header[:, 1], header[:, 7]
        metrics = tangent([s[0].numpy() for s in scores], counts, picked)
        rows.append(np.column_stack((ids, seat, counts, phase, outcome[ids]*(1-2*seat), scores[0][1].numpy(), metrics)))
        if len(rows) in (10, 100, 500):
            print(lane, len(rows), int(positions.sum()), round(perf_counter()-start, 2), flush=True)

    proof = replay(path, exe, observe=observe)
    require(proof['complete'] == 432 and not proof['recovered']
            and all(positions[i] == len(choices[i]) for i in keep), 'Incomplete or recovered original replay')
    data = np.concatenate(rows)
    require(data.shape == (positions.sum(), len(FIELDS)) and np.isfinite(data).all(), 'Invalid score records')
    print(lane, data.shape, proof, flush=True)
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('job', choices=JOBS)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--stride', type=int, default=1)
    p.add_argument('--threads', type=int, default=5)
    args = p.parse_args()
    require(not args.out.exists() and 1 <= args.stride <= 430, 'Expected a new output and valid stride')
    import torch
    import model
    torch.set_num_threads(args.threads)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    root = Path('.neural')
    files = inputs(args.job, root)
    nets = []
    schema = torch.load(BytesIO(files['scratch.pt']), map_location='cpu', weights_only=True)['schema']
    require(schema['profile'] == 'manual-compact-9-pass', 'Unknown profile')
    for name in ['scratch.pt', 'lane0/0000.pt', 'lane1/0000.pt']:
        net, state = model.load(BytesIO(files[name]), schema, 'cpu')
        require(state['metadata']['teacher_free'] is True, 'Unexpected lineage')
        nets.append(net.eval())
    with torch.inference_mode(), tempfile.TemporaryDirectory(dir=root) as tmp:
        rows = [capture(files, args.exe, Path(tmp), i, nets, args.stride) for i in (0, 1)]
    with args.out.open('xb') as out:
        np.savez(out, job=args.job, archive=JOBS[args.job], fields=FIELDS, stride=args.stride,
                 exe=sha256(args.exe.read_bytes()).hexdigest(), lane0=rows[0], lane1=rows[1])


if __name__ == '__main__':
    main()
