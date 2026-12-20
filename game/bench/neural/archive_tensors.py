"""Losslessly pack the retired Rust JSONL tapes from early simulator parity work.

From game/ with zstandard installed use -IB bench/neural/archive_tensors.py
to preview. --pack replaces each raw tape only after verifying a full restore.
--check reads existing archives, --restore NAME restores one original in place
without overwriting anything. Scope excludes checkpoints and run directories.
Add --retired to any mode to use the separate pinned set of 429 early
simulator traces. Keep the .zst and .zst.json together for each restore.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import stat
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]/'.neural'
NAME = re.compile(r'rust-tensors-(?:[e-z]|live-r)-(?:standard|varied)\.jsonl')
BLOCK = 2**20
# Snapshot of the reviewed local names, lengths and modification times. A new
# recording cannot join this set simply by growing large enough or aging.
RETIRED = 'fb85e9abfa7c052d7728ed06a4b64f2dd030089d533d11004770e24fc2de68ad'
LAST_TRACE_NS = 1797599491275937500
MIN_BYTES = 10_000_000


def require(ok, why):
    if not ok:
        raise ValueError(why)


def stamp(path):
    info = path.lstat()
    require(path.parent == ROOT and path.resolve(strict=True) == path and stat.S_ISREG(info.st_mode)
            and not (getattr(info, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)
            and info.st_nlink == 1, 'Expected a single regular local file')
    return info.st_ino, info.st_size, info.st_mtime_ns


def trace_name(name):
    # The target files are still consumed by test_turn_memory.py --archive.
    return (re.fullmatch(r'[A-Za-z0-9_-]+\.jsonl', name)
            and not name.lower().startswith(('target-', 'rust-tensors-')))


def trace_header(path):
    with path.open('rb') as src:
        first = json.loads(src.readline(64*1024))
    require(first.get('type') == 'game' and first.get('version') in (1, 2)
            and {'index', 'seed', 'mode', 'corp', 'runner', 'catalog'} <= first.keys(),
            'Expected simulator trace')


def trace_inventory():
    """Authenticate the entire group before packing even one tape, including on resume."""
    inventory = {}
    raw = {}
    for path in ROOT.glob('*.jsonl'):
        if not trace_name(path.name):
            continue
        info = path.lstat()
        if info.st_size > MIN_BYTES and info.st_mtime_ns <= LAST_TRACE_NS:
            raw[path.name] = stamp(path)
            inventory[path.name] = raw[path.name][1:]
    for path in ROOT.glob('*.jsonl.zst.json'):
        name = path.name.removesuffix('.zst.json')
        if not trace_name(name):
            continue
        stamp(path)
        spec = json.loads(path.read_bytes())
        if spec.get('group') == RETIRED:
            stamp(ROOT/(name+'.zst'))
            entry = spec['content']['bytes'], spec['mtime']
            require(spec['name'] == name and inventory.setdefault(name, entry) == entry,
                    'Conflicting retirement receipt')
    require(sha256(json.dumps(inventory, sort_keys=True).encode()).hexdigest() == RETIRED,
            'Changed retired trace inventory')
    for name in raw:
        trace_header(ROOT/name)
    return inventory, raw


def copy_hash(source, output=None):
    value = sha256()
    size = 0
    while chunk := source.read(BLOCK):
        size += len(chunk)
        value.update(chunk)
        if output is not None:
            output.write(chunk)
    return dict(bytes=size, sha256=value.hexdigest())


def expand(path, expected, output=None):
    import zstandard as zstd
    with path.open('rb') as src, zstd.ZstdDecompressor().stream_reader(src) as dec:
        require(copy_hash(dec, output) == expected, 'Restored content changed')


def publish(source, target):
    if os.name == 'nt':
        source.rename(target)  # Windows refuses an existing destination.
    else:
        os.link(source, target)
        source.unlink()


def handle(name, mode, *, retired=False, source=None):
    require(trace_name(name) if retired else NAME.fullmatch(name), 'Unexpected tape name')
    raw = ROOT/name
    packed = ROOT/(name+'.zst')
    proof = ROOT/(name+'.zst.json')
    if retired and mode in ('preview', 'pack'):
        require(stamp(raw) == source, 'Changed trace since inventory')
    if mode == 'preview':
        return name, stamp(raw)[1]
    with TemporaryDirectory(dir=ROOT) as tmp:
        if mode == 'pack' and not os.path.lexists(packed):
            import zstandard as zstd
            original = stamp(raw)
            require(not retired or original == source, 'Changed trace before packing')
            require(not os.path.lexists(proof) and original[2] < time.time_ns()-48*3600*10**9,
                    'Recent tape or conflicting receipt')
            temp = Path(tmp)/packed.name
            record = Path(tmp)/proof.name
            with raw.open('rb') as src, temp.open('xb') as dest:
                encoder = zstd.ZstdCompressor(level=2, write_checksum=True)
                with encoder.stream_writer(dest, size=original[1], closefd=False) as out:
                    expected = copy_hash(src, out)
                dest.flush()
                os.fsync(dest.fileno())
            require(expected['bytes'] == original[1] and stamp(raw) == original
                    and temp.stat().st_size < original[1], 'Input changed or packing ineffective')
            with record.open('xb') as f:
                spec = dict(name=name, content=expected, mtime=original[2])
                if retired:
                    spec['group'] = RETIRED
                f.write(json.dumps(spec).encode())
                f.flush()
                os.fsync(f.fileno())
            # Publish without clobbering an existing tape or another writer.
            for staged, target in ((temp, packed), (record, proof)):
                publish(staged, target)
        saved, receipt = stamp(packed), stamp(proof)
        spec = json.loads(proof.read_bytes())
        require(spec['name'] == name, 'Unexpected receipt')
        expected = spec['content']
        if retired:
            require(spec.get('group') == RETIRED and expected['bytes'] > MIN_BYTES
                    and spec['mtime'] <= LAST_TRACE_NS, 'Unexpected retired trace receipt')
        if mode == 'restore':
            target = Path(tmp)/name
            require(not os.path.lexists(raw), 'Original already exists')
            with target.open('xb') as dest:
                expand(packed, expected, dest)
            if retired:
                trace_header(target)
            require(stamp(packed) == saved and stamp(proof) == receipt, 'Changed during restore')
            os.utime(target, ns=(time.time_ns(), spec['mtime']))
            publish(target, raw)
        else:
            expand(packed, expected)
            if mode == 'pack':
                original = stamp(raw)
                require(not retired or original == source, 'Changed trace during verification')
                require(original[2] == spec['mtime'] < time.time_ns()-48*3600*10**9, 'Changed original')
                with raw.open('rb') as src:
                    require(copy_hash(src) == expected, 'Content mismatch')
                require(stamp(raw) == original and stamp(packed) == saved and stamp(proof) == receipt,
                        'Changed during readback')
                raw.unlink()
    return name, expected['bytes'], saved[1]


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--retired', action='store_true', help='Use the separate early simulator trace set')
    modes = cli.add_mutually_exclusive_group()
    modes.add_argument('--pack', action='store_true')
    modes.add_argument('--check', action='store_true')
    modes.add_argument('--restore', metavar='NAME')
    args = cli.parse_args()
    require(ROOT.is_dir() and ROOT.resolve() == ROOT and Path.cwd() == ROOT.parent,
            'Run in game/ with local tapes')
    mode = 'restore' if args.restore else 'check' if args.check else 'pack' if args.pack else 'preview'
    sources = {}
    if args.restore:
        # A single tape and its receipt suffice even if other archives are missing.
        names = [args.restore]
    elif args.retired:
        inventory, sources = trace_inventory()
        names = sorted(inventory if args.check else sources)
    elif args.check:
        names = sorted(p.stem for p in ROOT.glob('rust-tensors-*.jsonl.zst') if NAME.fullmatch(p.stem))
    else:
        names = sorted(p.name for p in ROOT.glob('rust-tensors-*.jsonl') if NAME.fullmatch(p.name))
    before = shutil.disk_usage(ROOT).free
    with ThreadPoolExecutor(2) as pool:
        results = []
        for row in pool.map(lambda name: handle(name, mode, retired=args.retired, source=sources.get(name)), names):
            results.append(row)
            print(*row, flush=True)
    print(json.dumps(dict(mode=mode, files=len(names), raw=sum(r[1] for r in results),
                          saved=sum(r[2] for r in results if len(r) > 2),
                          free_before=before, free_after=shutil.disk_usage(ROOT).free)))
