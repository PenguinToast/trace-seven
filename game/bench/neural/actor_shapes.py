"""Record compact-9 inference shapes and live table sizes on audited Scratch games.

From game/ run with CPU Torch and complete accepted Native workload files.
Store only counts, sizes and proof identities. No model, training, or GPU.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
from struct import Struct

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require

WIDTH = Struct('<hh')


def capture(path, exe):
    from native import manual_profile, manual_features
    from native_replay import replay

    marker = path.with_suffix('.ready.json').read_bytes()
    files = json.loads(marker)['files']
    for suffix in ('.json', '.choices.json', '.audit.json'):
        require(sha256(path.with_suffix(suffix).read_bytes()).hexdigest() == files[suffix],
                f'Unverified file for {path}')
    spec = json.loads(path.read_bytes())
    require(spec['games'] == len(spec['pairs']) == 432 and spec['parallel'] == 384
            and manual_profile(spec['forced_passes'], **manual_features(spec)) == 'manual-compact-9-pass',
            'Expected a complete compact-9 training workload')
    frames = []

    def observe(batch):
        boards, moves = zip(*(WIDTH.unpack_from(x['row']) for x in batch))
        frames.append((len(batch), max(boards), max(moves), sum(boards), sum(moves)))

    proof = replay(path, exe, observe=observe)
    require(proof['complete'] == 432 and proof['rows'] == sum(row[0] for row in frames),
            'Incomplete compact replay')
    return dict(marker=sha256(marker).hexdigest(), workload=files['.json'], proof=proof, frames=frames)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('paths', type=Path, nargs='*')
    p.add_argument('--archives', nargs='+', choices=['ppo-428-a', 'ppo-428-b'], default=[])
    p.add_argument('--prior', type=Path, help='Continue from the same simulator, skipping duplicate workloads')
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    require(not args.out.exists(), 'Choose a new output')
    data = dict(exe=sha256(args.exe.read_bytes()).hexdigest(), records=[])
    def append(record):
        if all(r['workload'] != record['workload'] for r in data['records']):
            print(json.dumps(record['proof']), flush=True)
            data['records'].append(record)

    if args.prior:
        prior = json.loads(args.prior.read_bytes())
        require(data['exe'] == prior['exe'], 'Changed simulator')
        for record in prior['records']:
            append(record)
    for path in args.paths:
        append(capture(path, args.exe))
    for job in args.archives:
        from update_transfer import inputs
        files = inputs(job, Path('.neural'))
        with tempfile.TemporaryDirectory(dir='.neural') as tmp:
            for lane in ('lane0', 'lane1'):
                path = Path(tmp)/(job+'-'+lane+'.json')
                for suffix in ('.json', '.choices.json', '.audit.json', '.ready.json'):
                    path.with_suffix(suffix).write_bytes(files[lane+'/0000'+suffix])
                record = capture(path, args.exe)
                record['proof']['workload'] = path.name
                append(record)
    require(data['records'], 'Supply at least one workload')
    with args.out.open('x') as stream:
        json.dump(data, stream, allow_nan=False)
