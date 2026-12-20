"""E841. Stage the E840 table builder in an isolated E763 + E831 worker.

Use CPU Torch from game/ with CUDA hidden, Bun, TRACE7_ENCODER_LIBRARY and
TRACE7_COMPACT_STREAM_LIBRARY. Never write into an archived or live package.
"""
import argparse
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from dual_report import require
from segment_plan import members, read_plan
import stock_overlay as stock
from stock_overlay import PREFIX, digest
from stream_epoch import LIBRARIES

SPLIT = '00b4080067d43f9c684826773ffcaeee39d6ec538684c3e4fb40a0c358be57fb'
MODULES = {
    'compact_resident.py': '6c23c48c2e3c0a1135746c24b0484557709e91e263353c8e811491540cc48964',
    'streaming_resident.py': '2920589cb6651c118340150a58658acda87ed8edda93c1d264ac7d360c07f95c',
    'stream_epoch.py': '44130da4e59f1458ede26c441741a6a519090b907e0c377a09880c14bd8596d5',
}
LIB = '.neural/libcompact_stream.so'


def inject(raw):
    require(digest(raw) == SPLIT, 'Expected E831 on the original E763 package')
    text = raw.decode()
    old = """        resident = None
        if args.epochs and getattr(args, 'resident', False):
            from resident import Resident
            resident = Resident(sequences, model.spec, args.length, 'cpu' if warm['shared'] else model.device,
                                beliefs=False, pack_readout=getattr(args, 'pack_readout', False))
"""
    hook = """        from shared_epoch import prepare
        ordered = prepare(args, resident, teacher_free, warm['shared'])"""
    require(text.count(old) == text.count(hook) == 1, 'Unexpected resident entry point')
    text = text.replace(old, '').replace(hook, """        from stream_epoch import prepare
        resident, ordered = prepare(args, sequences, model.spec, teacher_free, warm['shared'])""")
    compile(text, 'native.py', 'exec')
    return text.encode()


def stage(folder, manifest):
    native = PREFIX+'native.py'
    require(manifest[native] == SPLIT, 'Apply the stock actor patch first')
    files = {LIB: Path('.neural/stream-linux-e840/linux-a/libcompact_stream.so').read_bytes()}
    require(digest(files[LIB]) == LIBRARIES['cuda'], 'Changed E840 library')
    for k, sha in MODULES.items():
        raw = (HERE/k).read_bytes().replace(b'\r\n', b'\n')
        require(digest(raw) == sha, 'Changed staging module '+k)
        compile(raw, k, 'exec')
        files[PREFIX+k] = raw
    require(files.keys().isdisjoint(manifest), 'Already staged')
    updated = inject((folder/native).read_bytes())
    for name, raw in files.items():
        with (folder/name).open('xb') as f:
            f.write(raw)
    (folder/native).write_bytes(updated)
    return manifest | {k: digest(v) for k, v in files.items()} | {native: digest(updated)}


def fixture(folder, arm, timing):
    """Use the TS oracle for the small probe and accepted replay for the full clock."""
    import numpy as np
    import json
    import natural_stream as history
    from natural_drift import replay
    record = history.sources(arm)[0]
    moves, checked = history.read(record)
    games = list(range(len(moves) if timing else 4))
    if timing:
        import native_replay
        frames = [[] for _ in games]
        def observe(batch):
            for r in batch:
                frames[r['i']].append(r)
        stats = native_replay.replay(record[0], history.source.EXE, observe=observe)
        require(stats['complete'] == len(games) and not stats['recovered'], 'Incomplete E769 replay')
    else:
        frames = replay(json.loads(record[0].read_bytes()), dict(actions=moves, audit=checked), games)
    arrays = {}
    for i in games:
        for seat, side in enumerate(history.SEATS):
            rows = []
            for row, move in zip(frames[i], moves[i], strict=True):
                if row['side'] == side:
                    data = np.frombuffer(row['row'], dtype='<i2').copy()
                    data[2] = move
                    rows.append(data)
            rows[-1][3] = 1 if checked[i]['winner'] == side else -1
            arrays[f'rows{2*i+seat}'] = np.concatenate(rows)
    policy = history.source.PARENTS[arm].read_bytes()
    require(digest(policy) == history.source.HASHES[arm], 'Different E712 parent')
    (folder/'parent.pt').write_bytes(policy)
    np.savez(folder/'rows.npz', **arrays)


def check(timing=False):
    root = Path('.neural/cloud-shared-e763')
    plan, _, manifest = read_plan(root)
    require(plan['inputs'] == stock.ARCHIVES['shared-e763'][0], 'Changed E763')
    with tempfile.TemporaryDirectory(dir='.neural') as scratch:
        folder = Path(scratch).resolve()
        members(root, plan, manifest, overlay=folder)
        expected = stage(folder, stock.stage(folder, manifest))
        require(all(digest((folder/k).read_bytes()) == v for k, v in expected.items()), 'Invalid worker copy')
        print('verified', len(expected), expected[PREFIX+'native.py'], flush=True)
        for arm in 'ab':
            fixture(folder, arm, timing)
            subprocess.run([sys.executable, '-IB', HERE/'stream_rehearsal.py', folder/PREFIX,
                            *([arm] if timing else [])], cwd=folder, check=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--timing', action='store_true')
    check(cli.parse_args().timing)
