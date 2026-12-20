"""E872. Do separate Scratch learners move toward the same decisions?

Use the training Python from game/ with CUDA hidden. Run with E851_ATTEMPT
--through 0, 120 or 240. Fixed E852 training histories, no new games.
Collect once per checkpoint. Cache only voluntary menus at temperature .6.
"""
import argparse
from dataclasses import replace
from io import BytesIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import circuit_panels as panels
import request_trial
from dual_report import digest, require
from segment_plan import read_plan

ROOT = Path('.neural/movement-e872')
GAMES = range(4, 430, 9)
TEMP = .6


def histories(arm):
    import native
    tape, spec, pin, _ = request_trial.capture(arm)
    stream = (chunk for header, body, _ in tape for chunk in (header, body))
    pipe = SimpleNamespace(stdin=BytesIO(), stdout=SimpleNamespace(read=lambda n: next(stream)))
    jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
    flags = ('live_ice', 'subroutines', 'captions', 'run_history', 'access_links', 'current_links')
    require(all(spec[key] for key in flags) and spec['forced_passes'], 'Different compact profile')
    driver = native.Driver(pipe, jobs, 384, True, shadow=True, defer_hashes=True,
                           **{k: spec[k] for k in flags})
    batches, keys = [], []
    for _, _, answers in tape:
        batch = driver.receive(0)['batch']
        require(len(answers) == len(batch), 'Changed replay length')
        if not batch:
            continue
        keep = []
        for row in batch:
            deal = row['i']
            if deal in GAMES:
                seat = native.SEATS.index(row['side'])
                n = int.from_bytes(row['row'][2:4], 'little')
                keep.append(row)
                if n > 1:
                    keys.append((deal, seat, n))
        if keep:
            batches.append(keep)
        driver.drain_hashes()
        driver.send(0, answers)
    require(next(stream, None) is None and not driver.active and not driver.remaining[0]
            and digest(b''.join(h.digest() for h in driver.hashes)) == request_trial.REFERENCE[arm][1]
            and pin == request_trial.transport.PINS[arm], 'Different archived histories')
    require({k[:2] for k in keys} == {(i, s) for i in GAMES for s in range(2)}, 'Missing a seat')
    return batches, np.array(keys, dtype=np.int32)


def predict(path, pin, batches):
    import torch
    import model
    from native_forward import Forward
    raw = path.read_bytes()
    require(digest(raw) == pin, 'Wrong policy')
    state = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass',
            'Wrong ancestry or schema')
    net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
    reader = Forward(net.eval(), None, 432, optimized=True)
    probs = []
    with torch.inference_mode():
        for batch in batches:
            # Advance through singletons, exactly as in collection. The
            # actor separates histories by (original game number, seat).
            scores = reader.step(batch, bf16=False)[0]
            counts = torch.tensor([int.from_bytes(x['row'][2:4], 'little') for x in batch])
            legal = torch.arange(scores.shape[1])[None, :] < counts[:, None]
            p = (scores/TEMP).masked_fill(~legal, -torch.inf).softmax(-1)
            probs.append(p[legal & (counts[:, None] > 1)].numpy())
    return np.concatenate(probs)


def cached(folder, arm, pin, batches, path):
    # Changes to selection, numerics or model source require new probabilities.
    file = folder/(arm+'-'+pin+'.npz')
    record = file.with_suffix('.sha256')
    if not file.exists():
        batch, keys = batches.get(arm) or histories(arm)
        batches[arm] = batch, keys
        p = predict(path, pin, batch)
        with file.open('xb') as out:
            np.savez(out, keys=keys, p=p)
        with record.open('x') as out:
            out.write(digest(file.read_bytes()))
        print('Scored', arm, pin[:12], len(keys), flush=True)
    raw = file.read_bytes()
    require(digest(raw) == record.read_text(), 'Damaged probability cache')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        keys, p = data['keys'], data['p']
    counts = keys[:, 2]
    require(keys.shape == (len(keys), 3) and np.all(counts > 1) and p.shape == (int(counts.sum()),)
            and np.all(np.isfinite(p) & (p >= 0))
            and np.allclose(np.add.reduceat(p, np.cumsum(counts)-counts), 1., atol=1e-6, rtol=0),
            'Invalid menu probabilities')
    return keys, p


def collect(attempt, through):
    import torch
    torch.set_num_threads(1)
    require(not torch.cuda.is_available(), 'Expected CPU replay')
    field = panels.study()
    # Independent extraction. Never write into the active evaluator's cache.
    with TemporaryDirectory(dir=ROOT) as temp:
        points, _ = panels.weights(attempt, through, replace(field, root=Path(temp)))
        _, _, files = read_plan(field.plan.TARGET)
        base = panels.FROZEN/'bench/neural'
        for file in ('model.py', 'native.py', 'native_forward.py'):
            require(digest((base/file).read_bytes()) == files[panels.SOURCE+'/bench/neural/'+file],
                    'Changed circuit inputs')
        sys.path.insert(0, str(base.resolve()))
        import model, native, native_forward
        for module in (model, native, native_forward):
            require(Path(module.__file__).resolve().parent == base.resolve(), 'Wrong replay implementation')
        version = digest((HERE/'shared_movement.py').read_bytes().replace(b'\r\n', b'\n')
                         +field.plan.PLAN.encode()+torch.__version__.encode())
        folder = ROOT/version
        folder.mkdir(exist_ok=True)
        rows = {}
        for arm in 'ab':
            frames, keys = {}, None
            for k, (path, pin) in points.items():
                current, p = cached(folder, arm, pin, frames, path)
                require(keys is None or np.array_equal(current, keys), 'Different observations')
                keys = current
                rows[arm, *k] = p
            rows[arm] = keys
            del frames
    return rows


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--through', choices=panels.AGES, type=int, required=True)
    args = cli.parse_args()
    ROOT.mkdir(exist_ok=True)
    data = collect(args.attempt.resolve(strict=True), args.through)
    if args.through:
        from movement_report import compare
        print(json.dumps(compare(data, args.through), allow_nan=False))
