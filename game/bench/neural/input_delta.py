"""Transport cloud_queue.build archives by content, without extracting any member.

The operator verifies the target and wire hashes against its pinned inputs.
The standalone worker accepts only the exact original compressed archive, so
an incompatible zlib version results in a cache miss, never an alternate tar.
Run: python -I -B input_delta.py BUNDLE DEST BASE1 [BASE2 ...]
"""
from contextlib import contextmanager
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
import tarfile
import tempfile
import zlib


_MAGIC = 'trace7-input-v1'
_LIMIT = 4 << 30
_TAR_LIMIT = 8 << 30
_MEMBERS = 50_000
_HEADER = 8192
_ZERO = bytes(512)


def _valid_hash(text):
    return isinstance(text, str) and re.fullmatch('[0-9a-f]{64}', text)


def _read(stream, size):
    data = stream.read(size)
    if len(data) != size:
        raise ValueError('Truncated input')
    return data


def _copy(source, size, dest=None):
    h = sha256()
    while size:
        data = _read(source, min(size, 1 << 20))
        h.update(data)
        if dest is not None:
            dest.write(data)
        size -= len(data)
    return h.hexdigest()


@contextmanager
def _input(path):
    path = Path(path)
    if path.is_symlink() or not path.is_file():
        raise ValueError('Expected a regular file')
    with path.open('rb') as file:
        size = os.fstat(file.fileno()).st_size
        if not 0 < size <= _LIMIT:
            raise ValueError('Invalid input size')
        digest = _copy(file, size)
        file.seek(0)
        try:
            with gzip.GzipFile(fileobj=file, mode='rb') as stream:
                yield stream, digest, size
        except (gzip.BadGzipFile, EOFError, zlib.error, tarfile.TarError) as exc:
            raise ValueError('Malformed input archive') from exc


@contextmanager
def _publish(path, stats, *, target=False):
    path = Path(path)
    if os.path.lexists(path):
        raise FileExistsError(path)
    with tempfile.TemporaryDirectory(dir=path.parent) as folder:
        temp = Path(folder) / 'output'
        with temp.open('xb') as file:
            with gzip.GzipFile(filename='', fileobj=file, mode='wb', compresslevel=1, mtime=0) as stream:
                yield stream
        size = temp.stat().st_size
        if size > _LIMIT:
            raise ValueError('Oversized compressed output')
        with temp.open('rb') as file:
            digest = _copy(file, size)
        if target:
            if (digest, size) != (stats['sha256'], stats['size']):
                raise ValueError('Target compressed SHA-256 or size mismatch')
        else:
            stats.update(bundle_sha256=digest, bundle_size=size)
        # Same-filesystem publication. Neither operation replaces a racing writer.
        if os.name == 'nt':
            os.rename(temp, path)
        else:
            os.link(temp, path)


def _member(name, size, previous):
    """Match the operator's scope, order and deterministic GNU tar metadata."""
    if (not isinstance(name, str) or not 0 < len(name) <= 4096
            or type(size) is not int or not 0 <= size <= _LIMIT):
        raise ValueError('Invalid member name or size')
    exe = name == 'bun' or bool(re.fullmatch(r'\.neural/progress-e[0-9]+[a-z]?', name))
    if previous is None:
        if name != 'bun':
            raise ValueError('Expected bun first')
    elif (previous != 'bun' and name <= previous
          or not re.fullmatch(r'\.neural/(?:[a-zA-Z0-9_][a-zA-Z0-9_.-]*/)*[a-zA-Z0-9_][a-zA-Z0-9_.-]*', name)
          or any(p.endswith('.') for p in name.split('/'))
          or not (exe or name in ('.neural/libframe_pack.so', '.neural/libboard_pack.so', '.neural/libactor_guard.so',
                                  '.neural/libunion_pack.so', '.neural/libframe_offsets.so',
                                  '.neural/libcompact_stream.so', '.neural/libcompleted_stream.so',
                                  '.neural/libcredit_stream.so', '.neural/libcredit_cache.so',
                                  '.neural/libactor_route.so')
                  or re.fullmatch(r'\.neural/[\w-]+-source/[\w./-]+\.(ts|py|json)', name)
                  or re.fullmatch(r'\.neural/peers-e538/peer-[0-3]\.pt', name)
                  or re.fullmatch(r'\.neural/(long-[def]|study|native-b|native-c2)/[\w./-]+\.(pt|json|jsonl)', name))):
        raise ValueError('Unexpected or unordered input path')
    info = tarfile.TarInfo(name)
    info.mode = 0o700 if exe else 0o600
    info.size = size
    return info


def _members(stream):
    """Yield bounded headers. Each caller consumes exactly the current body."""
    previous = None
    for index in range(_MEMBERS + 1):
        raw = _read(stream, 512)
        if raw == _ZERO:
            left = 512 + (-(stream.tell() + 512)) % tarfile.RECORDSIZE
            if not index or any(_read(stream, left)) or stream.read(1):
                raise ValueError('Invalid GNU tar trailer')
            return
        header = tarfile.TarInfo.frombuf(raw, 'utf8', 'strict')
        name = header.name
        if header.type == tarfile.GNUTYPE_LONGNAME:
            if not 1 <= header.size <= 4097:
                raise ValueError('Invalid GNU long name')
            payload = _read(stream, header.size + (-header.size % 512))
            name = payload[:header.size-1].decode('ascii')
            block = _read(stream, 512)
            raw += payload + block
            header = tarfile.TarInfo.frombuf(block, 'utf8', 'strict')
        member = _member(name, header.size, previous)
        if (index == _MEMBERS or stream.tell() + member.size > _TAR_LIMIT
                or raw != member.tobuf(format=tarfile.GNU_FORMAT)):
            raise ValueError('Noncanonical or oversized input tar')
        yield index, member
        if any(_read(stream, -member.size % 512)):
            raise ValueError('Invalid tar padding')
        previous = member.name


def _line(out, *record):
    out.write(json.dumps(record, separators=(',', ':')).encode('ascii') + b'\n')


def _record(stream, count):
    line = stream.readline(_HEADER)
    if not line.endswith(b'\n'):
        raise ValueError('Missing or oversized delta record')
    row = json.loads(line)
    if not isinstance(row, list) or len(row) != count:
        raise ValueError('Invalid delta record')
    return row


def _stats(digest, size):
    return dict(sha256=digest, size=size, files=0, reused=0, reused_bytes=0)


def _count(stats, size, reference):
    stats['files'] += 1
    if reference is not None:
        stats['reused'] += 1
        stats['reused_bytes'] += size


def prepare(target_archive: Path, trusted_base_archives: list[Path], bundle: Path) -> dict:
    """Encode unique literals once. References contain no local filesystem paths."""
    known = {}
    for path in trusted_base_archives:
        with _input(path) as (stream, digest, _):
            for index, member in _members(stream):
                key = _copy(stream, member.size), member.size
                known.setdefault(key, (digest, index))
    with _input(target_archive) as (stream, digest, size):
        stats = _stats(digest, size)
        with _publish(bundle, stats) as out:
            _line(out, _MAGIC, digest, size)
            for _, member in _members(stream):
                with tempfile.SpooledTemporaryFile(max_size=16 << 20, dir=Path(bundle).parent) as temp:
                    key = _copy(stream, member.size, temp), member.size
                    ref = known.get(key)
                    _line(out, member.name, *key, ref)
                    if ref is None:
                        temp.seek(0)
                        _copy(temp, member.size, out)
                        known[key] = 'repeat'
                    _count(stats, member.size, ref)
            _line(out, None, None, None, None)
    return stats


def _decode(stream, stats, spool):
    rows, offsets, needed = [], {}, {}
    total = 0
    previous = None
    while True:
        name, digest, size, ref = _record(stream, 4)
        if name is digest is size is ref is None:
            if not rows or stream.read(1):
                raise ValueError('Invalid delta trailer')
            return rows, offsets, needed
        member = _member(name, size, previous)
        total += len(member.tobuf(format=tarfile.GNU_FORMAT)) + size + (-size % 512)
        if len(rows) >= _MEMBERS or total > _TAR_LIMIT or not _valid_hash(digest):
            raise ValueError('Oversized delta or invalid digest')
        key = digest, size
        if ref is None:
            if key in offsets:
                raise ValueError('Duplicate literal')
            offsets[key] = spool.tell()
            if _copy(stream, size, spool) != digest:
                raise ValueError('Literal digest mismatch')
        elif ref == 'repeat':
            if key not in offsets:
                raise ValueError('Missing earlier literal')
        elif (isinstance(ref, list) and len(ref) == 2 and _valid_hash(ref[0])
              and type(ref[1]) is int and 0 <= ref[1] < _MEMBERS):
            if needed.setdefault(ref[0], {}).setdefault(ref[1], key) != key:
                raise ValueError('Inconsistent reference')
        else:
            raise ValueError('Invalid member reference')
        rows.append((member, key))
        _count(stats, size, ref)
        previous = name


def apply(bundle: Path, bases: list[Path], destination: Path) -> dict:
    """Verify pinned bases, referenced bodies and the complete recompressed output."""
    with _input(bundle) as (stream, wire_hash, wire_size):
        magic, digest, size = _record(stream, 3)
        if magic != _MAGIC or not _valid_hash(digest) or type(size) is not int or not 0 < size <= _LIMIT:
            raise ValueError('Invalid input delta header')
        stats = _stats(digest, size)
        stats.update(bundle_sha256=wire_hash, bundle_size=wire_size)
        with tempfile.TemporaryFile(dir=Path(destination).parent) as spool:
            rows, offsets, needed = _decode(stream, stats, spool)
            for path in bases:
                if not needed:
                    break
                with _input(path) as (base, key, _):
                    wanted = needed.pop(key, None)
                    if not wanted:
                        continue
                    for index, member in _members(base):
                        if index not in wanted:
                            base.seek(member.size, os.SEEK_CUR)
                            continue
                        ref = wanted.pop(index)
                        offsets[ref] = spool.tell()
                        if ref[1] != member.size or ref[0] != _copy(base, member.size, spool):
                            raise ValueError('Referenced member mismatch')
                    if wanted:
                        raise ValueError('Missing base member')
            if needed:
                raise ValueError('Missing or changed base archive')
            with _publish(destination, stats, target=True) as out:
                with tarfile.open(fileobj=out, mode='w', format=tarfile.GNU_FORMAT) as tar:
                    for member, key in rows:
                        spool.seek(offsets[key])
                        tar.addfile(member, spool)
    return stats


if __name__ == '__main__':
    if len(sys.argv) < 3:
        raise SystemExit('Usage: input_delta.py BUNDLE DEST [BASE ...]')
    print(json.dumps(apply(Path(sys.argv[1]), list(map(Path, sys.argv[3:])), Path(sys.argv[2]))))
