"""Losslessly pack the retired Rust JSONL tapes from early simulator parity work.

From game/ with zstandard installed use -IB bench/neural/archive_tensors.py
to preview. --pack replaces each raw tape only after verifying a full restore.
--check reads existing archives, --restore NAME restores one original in place
without overwriting anything. Scope excludes checkpoints and run directories.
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


def require(ok, why):
    if not ok:
        raise ValueError(why)


def stamp(path):
    info = path.lstat()
    require(path.parent == ROOT and path.resolve(strict=True) == path and stat.S_ISREG(info.st_mode)
            and not (getattr(info, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)
            and info.st_nlink == 1, 'Expected a single regular local file')
    return info.st_ino, info.st_size, info.st_mtime_ns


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


def handle(name, mode):
    require(NAME.fullmatch(name), 'Unexpected tape name')
    raw = ROOT/name
    packed = ROOT/(name+'.zst')
    proof = ROOT/(name+'.zst.json')
    if mode == 'preview':
        return name, stamp(raw)[1]
    with TemporaryDirectory(dir=ROOT) as tmp:
        if mode == 'pack' and not os.path.lexists(packed):
            import zstandard as zstd
            original = stamp(raw)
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
                f.write(json.dumps(dict(name=name, content=expected, mtime=original[2])).encode())
                f.flush()
                os.fsync(f.fileno())
            # Publish without clobbering an existing tape or another writer.
            for source, target in ((temp, packed), (record, proof)):
                publish(source, target)
        saved, receipt = stamp(packed), stamp(proof)
        spec = json.loads(proof.read_bytes())
        require(spec['name'] == name, 'Unexpected receipt')
        expected = spec['content']
        if mode == 'restore':
            target = Path(tmp)/name
            require(not os.path.lexists(raw), 'Original already exists')
            with target.open('xb') as dest:
                expand(packed, expected, dest)
            os.utime(target, ns=(time.time_ns(), spec['mtime']))
            publish(target, raw)
        else:
            expand(packed, expected)
            if mode == 'pack':
                original = stamp(raw)
                require(original[2] == spec['mtime'] < time.time_ns()-48*3600*10**9, 'Changed original')
                with raw.open('rb') as src:
                    require(copy_hash(src) == expected, 'Content mismatch')
                require(stamp(raw) == original and stamp(packed) == saved and stamp(proof) == receipt,
                        'Changed during readback')
                raw.unlink()
    return name, expected['bytes'], saved[1]


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    modes = cli.add_mutually_exclusive_group()
    modes.add_argument('--pack', action='store_true')
    modes.add_argument('--check', action='store_true')
    modes.add_argument('--restore', metavar='NAME')
    args = cli.parse_args()
    require(ROOT.is_dir() and ROOT.resolve() == ROOT and Path.cwd() == ROOT.parent,
            'Run in game/ with local tapes')
    mode = 'restore' if args.restore else 'check' if args.check else 'pack' if args.pack else 'preview'
    if args.restore:
        names = [args.restore]
    elif args.check:
        names = sorted(p.stem for p in ROOT.glob('rust-tensors-*.jsonl.zst') if NAME.fullmatch(p.stem))
    else:
        names = sorted(p.name for p in ROOT.glob('rust-tensors-*.jsonl') if NAME.fullmatch(p.name))
    before = shutil.disk_usage(ROOT).free
    with ThreadPoolExecutor(2) as pool:
        results = []
        for row in pool.map(lambda name: handle(name, mode), names):
            results.append(row)
            print(*row, flush=True)
    print(json.dumps(dict(mode=mode, files=len(names), raw=sum(r[1] for r in results),
                          saved=sum(r[2] for r in results if len(r) > 2),
                          free_before=before, free_after=shutil.disk_usage(ROOT).free)))
