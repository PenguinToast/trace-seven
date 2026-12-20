"""Check a new local simulator on E699 without running the same fixed games twice.

Sample one update per 18 rounds in each lane and every repaired update.
Use --replay to fill missing receipts. Default readback never runs a game.
Receipts are local diagnostics, never authorization for training or a
substitute for the independent TypeScript check on every new rollout.
"""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import sys
from tempfile import NamedTemporaryFile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from engine_release import check_round, require


def digest(path):
    with path.open('rb') as f:
        return file_digest(f, 'sha256').hexdigest()


def verifier():
    here = Path(__file__).parent
    sources = ['native.py', 'native_audit.py', 'native_replay.py', 'engine_release.py', 'span_transcripts.py']
    return sha256(b''.join(bytes.fromhex(digest(here / s)) for s in sources)).hexdigest()


def sample(graph, through):
    require(type(through) is int and 0 < through <= 144, 'Invalid E699 length')
    for arm in 'ab':
        folder = graph / (arm + '-graph')
        require((folder / f'{through-1:04d}.pt').stat().st_size > 0, 'Wait for both saved checkpoints')
        for i in range(through):
            path = folder / f'{i:04d}.json'
            audit = json.loads(path.with_suffix('.audit.json').read_bytes())
            if not i % 18 or audit['replayed'] or audit['disputed']:
                yield path


def inputs(path):
    return {ext: digest(path.with_suffix(ext)) for ext in ('.json', '.choices.json', '.audit.json', '.pt')}


def check(paths, exe, pin, cache, *, replay=None):
    require(digest(exe) == pin, 'Unexpected executable')
    require(os.environ.get('TRACE7_WIRE_LISTS') != '1', 'Expected ordinary manual replay')
    source = verifier()
    seen, records = set(), []
    fresh = 0
    totals = dict(games=0, complete=0, steps=0, rows=0, recovered=0, seconds=0.)
    for path in paths:
        meta = dict(exe=pin, verifier=source, path=path.as_posix(), inputs=inputs(path))
        key = sha256(json.dumps(meta, sort_keys=True).encode()).hexdigest()
        receipt = cache / (key + '.json')
        missing = not receipt.exists()
        if missing:
            require(replay is not None, f'No matching receipt for {path}')
            row = replay(path, exe)
            require(digest(exe) == pin and inputs(path) == meta['inputs'] and verifier() == source,
                    'Build, verifier or training files changed during replay')
            record = dict(meta=meta, row=row)
        else:
            record = json.loads(receipt.read_bytes())
            require(record['meta'] == meta, 'Changed replay identity')
            row = record['row']
        check_round(path, row, seen)
        if missing:
            cache.mkdir(parents=True, exist_ok=True)
            with NamedTemporaryFile('w', dir=cache, delete=False) as out:
                json.dump(record, out, allow_nan=False)
            Path(out.name).replace(receipt)
            fresh += 1
        for k in totals:
            totals[k] += row[k]
        records.append(digest(receipt))
    require(records and len(records) == len(set(records)), 'Empty or repeated sample')
    require(digest(exe) == pin and verifier() == source, 'Changed build or verifier')
    return dict(exe=pin, verifier=source, updates=len(records), replayed_updates=fresh,
                evidence=sha256(''.join(records).encode()).hexdigest(), distinct=len(seen), **totals)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('exe', type=Path)
    p.add_argument('--sha256', required=True)
    p.add_argument('--through', required=True, type=int, help='Number of completed rounds in each lane')
    p.add_argument('--replay', action='store_true')
    args = p.parse_args()
    replay = None
    if args.replay:
        from native_replay import replay
    paths = sample(Path('.neural/after-e699/graph'), args.through)
    print(json.dumps(check(paths, args.exe, args.sha256, args.exe.parent/'parity', replay=replay),
                     allow_nan=False))
