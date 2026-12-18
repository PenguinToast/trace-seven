"""Lossless SSH transport for an already committed queue snapshot.

Worker: pack(source, destination, known(lookup), job). The wire gzip carries
the original tar, except that nonempty .pt bodies have a one-byte tag and
may be replaced by their SHA-256. Neither filenames nor offsets are supplied
by a reference. The operator rebuilds from previously validated local archives
and/or earlier literals, then verifies the full uncompressed tar. The final
gzip container can differ from the worker's. No extraction or model loading.
Keep this file standalone for pinned workers.
"""
from contextlib import contextmanager
import gzip
from hashlib import sha256
import io
import os
from pathlib import Path
import re
import tarfile
import tempfile
import zlib


_MAGIC = b'T7delta\x01'
_LIMIT = 4 * 1024**3
_TAR_LIMIT = 8 * 1024**3
_MEMBERS = 50_000
_CHUNK = 1024**2
_SUFFIXES = ('.pt', '.json', '.jsonl', '.log', '.csv', '.out', '.err')
_BLOCK = 512
_ZERO = bytes(_BLOCK)


def _digest(text):
    return isinstance(text, str) and re.fullmatch('[0-9a-f]{64}', text)


def _keys(pairs):
    if not isinstance(pairs, (list, tuple)):
        raise ValueError('Invalid checkpoint index')
    result = set()
    for pair in pairs:
        if (not isinstance(pair, (tuple, list)) or len(pair) != 2 or not _digest(pair[0])
                or type(pair[1]) is not int or not 0 < pair[1] <= _LIMIT):
            raise ValueError('Invalid checkpoint digest or size')
        result.add(tuple(pair))
    return result


def known(lookup):
    """JSON-safe public index. Never send a local filename or offset."""
    return [list(k) for k in sorted(_keys(list(lookup)))]


def _read(stream, n):
    block = stream.read(n)
    if len(block) != n:
        raise ValueError('Truncated snapshot')
    return block


def _copy(src, size, *writes):
    while size:
        data = _read(src, min(_CHUNK, size))
        for write in writes:
            write(data)
        size -= len(data)


@contextmanager
def _input(path, *, stamp=None, source=None):
    # Only operator-supplied file paths. No paths from an archive are opened.
    path = Path(path)
    if path.is_symlink() or not path.is_file() or not 0 < path.stat().st_size <= _LIMIT:
        raise ValueError('Unsafe or oversized input')
    with path.open('rb') as file:
        if stamp is not None or source is not None:
            h = sha256()
            size = os.fstat(file.fileno()).st_size
            _copy(file, size, h.update)
            if stamp is not None and (size != stamp['size'] or h.hexdigest() != stamp['sha256']):
                raise ValueError('Delta size or digest mismatch')
            if source is not None:
                source['source_sha256'] = h.hexdigest()
            file.seek(0)
        try:
            with gzip.GzipFile(fileobj=file, mode='rb') as stream:
                yield stream
        except (gzip.BadGzipFile, EOFError, zlib.error, tarfile.TarError) as exc:
            raise ValueError('Malformed snapshot') from exc


@contextmanager
def _output(destination, info):
    """Expose only completed files. Never overwrite a prior generation."""
    path = Path(destination)
    with tempfile.TemporaryDirectory(dir=path.parent) as folder:
        tmp = Path(folder) / 'output'
        digest = sha256()
        with tmp.open('xb') as file:
            with gzip.GzipFile(filename='', fileobj=file, mode='wb', mtime=0, compresslevel=1) as out:
                def write(chunk):
                    out.write(chunk)
                    if file.tell() > _LIMIT:
                        raise ValueError('Oversized compressed snapshot')
                yield write
            size = file.tell()
            if size > _LIMIT:
                raise ValueError('Oversized compressed snapshot')
        with tmp.open('rb') as file:
            _copy(file, size, digest.update)
        info.update(size=size, sha256=digest.hexdigest())
        if os.name == 'nt':
            os.rename(tmp, path)
        else:
            os.link(tmp, path)


def _header(stream, block):
    """Accept queue_pack's regular files and bounded per-file PAX headers."""
    member = tarfile.TarInfo.frombuf(block, 'utf-8', 'strict')
    if member.type == tarfile.XHDTYPE:
        if not 0 < member.size <= 64 * 1024:
            raise ValueError('Invalid PAX header size')
        payload = _read(stream, member.size)
        pad = _read(stream, -member.size % _BLOCK)
        header = _read(stream, _BLOCK)
        actual = tarfile.TarInfo.frombuf(header, 'utf-8', 'strict')
        if (any(pad) or actual.type not in (tarfile.REGTYPE, tarfile.AREGTYPE)
                or b'GNU.sparse' in payload):
            raise ValueError('Unsupported PAX header')
        block += payload + pad + header
        # Parse long paths exactly as tarfile does, with no access to data.
        with tarfile.open(fileobj=io.BytesIO(block), mode='r:') as tar:
            member = tar.next()
        if (member is None or member.offset_data != len(block) or member.size != actual.size
                or set(member.pax_headers) - {'path', 'mtime', 'atime', 'ctime', 'uid', 'gid', 'uname', 'gname'}):
            raise ValueError('Unexpected PAX metadata')
    if (member.type not in (tarfile.REGTYPE, tarfile.AREGTYPE) or member.issparse()
            or member.linkname or not 0 <= member.size <= _LIMIT):
        raise ValueError('Expected a regular data member')
    return member, block


def _walk(stream, job, literal, checkpoint):
    """Validate the operator's declared outputs and replay every raw byte."""
    if (not re.fullmatch(r'[a-z][a-z0-9-]{1,79}', job['name'])
            or any(not re.fullmatch(r'\.neural/[a-z][a-z0-9-]+', s) for s in job['outputs'])):
        raise ValueError('Invalid job scope')
    log = 'reports/' + job['name'] + '.log'
    roots = tuple(s + '/' for s in job['outputs'])
    seen = set()
    pos = 0
    while True:
        block = _read(stream, _BLOCK)
        if block == _ZERO:
            break
        member, header = _header(stream, block)
        name = member.name
        if name != log and not (name.startswith(roots) and name.endswith(_SUFFIXES)
                                and re.fullmatch(r'\.neural/(?:[a-zA-Z0-9_][a-zA-Z0-9_.-]*/)*[a-zA-Z0-9_][a-zA-Z0-9_.-]*', name)
                                and all(not part.endswith('.') for part in name.split('/'))):
            raise ValueError('Undeclared snapshot member')
        size = member.size
        pos += len(header)
        if name in seen or len(seen) >= _MEMBERS or pos + size > _TAR_LIMIT:
            raise ValueError('Duplicate or oversized snapshot')
        seen.add(name)
        literal(header)
        if name.endswith('.pt') and size:
            checkpoint(size, pos)
        else:
            _copy(stream, size, literal)
        padding = _read(stream, -size % _BLOCK)
        if any(padding):
            raise ValueError('Invalid snapshot padding')
        literal(padding)
        pos += size + len(padding)
    if log not in seen:
        raise ValueError('Missing job log')
    trailer = 0
    while block:
        trailer += len(block)
        if any(block) or pos + trailer > _TAR_LIMIT:
            raise ValueError('Invalid snapshot trailer')
        literal(block)
        block = stream.read(_CHUNK)
    if trailer < 2 * _BLOCK or trailer % _BLOCK:
        raise ValueError('Incomplete snapshot trailer')
    return pos + trailer


def index(archives):
    """Map (digest, size) to a trusted local (gzip path, raw offset)."""
    lookup = {}
    for path, job in archives:
        with _input(path) as stream:
            def remember(size, offset):
                h = sha256()
                _copy(stream, size, h.update)
                lookup.setdefault((h.hexdigest(), size), (Path(path), offset))
            _walk(stream, job, lambda _: None, remember)
    return lookup


def pack(source, destination, known, job):
    """On the worker, encode literal bytes or whole-checkpoint references."""
    available = _keys(known)
    stamp = dict(reused=0, saved_bytes=0)
    raw = sha256()
    with _input(source, source=stamp) as stream, _output(destination, stamp) as write:
        write(_MAGIC)

        def literal(data):
            raw.update(data)
            write(data)

        def encode(size, _offset):
            h = sha256()
            # One checkpoint at a time, independent of total queue length.
            with tempfile.SpooledTemporaryFile(max_size=48 * 1024**2) as temp:
                _copy(stream, size, raw.update, h.update, temp.write)
                key = h.hexdigest(), size
                if key in available:
                    write(b'R' + h.digest())
                    stamp['reused'] += 1
                    stamp['saved_bytes'] += size
                else:
                    write(b'L')
                    temp.seek(0)
                    _copy(temp, size, write)
                    available.add(key)

        stamp['tar_size'] = _walk(stream, job, literal, encode)
        stamp['tar_sha256'] = raw.hexdigest()
    return stamp


def _fill(raw, source, holes):
    # Read each prior archive in increasing offset order, even for B,A,B,A.
    for (offset, digest, size), destinations in sorted(holes.items()):
        h = sha256()
        if source.seek(offset) != offset:
            raise ValueError('Missing prior checkpoint')
        done = 0
        while done < size:
            chunk = _read(source, min(_CHUNK, size - done))
            h.update(chunk)
            for target in destinations:
                raw.seek(target + done)
                raw.write(chunk)
            done += len(chunk)
            if source is raw:
                source.seek(offset + done)
        if h.hexdigest() != digest:
            raise ValueError('Referenced checkpoint changed')


def restore(delta, destination, lookup, job, stamp):
    """Restore an intact .tar.gz and return its compressed SHA-256."""
    if (not isinstance(stamp, dict)
            or any(not _digest(stamp.get(k)) for k in ('sha256', 'source_sha256', 'tar_sha256'))
            or any(type(stamp.get(k)) is not int or not 0 <= stamp[k] <= cap
                   for k, cap in [('size', _LIMIT), ('tar_size', _TAR_LIMIT),
                                  ('reused', _MEMBERS), ('saved_bytes', _TAR_LIMIT)])):
        raise ValueError('Invalid snapshot stamp')
    holes = {}
    local = {}
    count = saved = 0
    with tempfile.TemporaryFile(dir=Path(destination).parent) as raw:
        with _input(delta, stamp=stamp) as stream:
            if _read(stream, len(_MAGIC)) != _MAGIC:
                raise ValueError('Unknown snapshot delta')

            def decode(size, offset):
                nonlocal count, saved
                tag = _read(stream, 1)
                if tag == b'L':
                    h = sha256()
                    _copy(stream, size, h.update, raw.write)
                    local[h.hexdigest(), size] = None, offset
                elif tag == b'R':
                    key = _read(stream, 32).hex(), size
                    ref = local.get(key) or lookup.get(key)
                    if ref is None:
                        raise ValueError('Unavailable checkpoint reference')
                    path, start = ref
                    holes.setdefault(path, {}).setdefault((start, *key), []).append(offset)
                    count += 1
                    saved += size
                    raw.seek(offset + size)
                else:
                    raise ValueError('Unknown checkpoint tag')

            size = _walk(stream, job, raw.write, decode)
            if (size, count, saved) != (stamp['tar_size'], stamp['reused'], stamp['saved_bytes']):
                raise ValueError('Inconsistent snapshot stamp')
        for path, blocks in holes.items():
            if path is None:
                _fill(raw, raw, blocks)
            else:
                with _input(path) as source:
                    _fill(raw, source, blocks)
        raw.seek(0)
        h = sha256()
        result = {}
        with _output(destination, result) as write:
            _copy(raw, size, h.update, write)
            if h.hexdigest() != stamp['tar_sha256']:
                raise ValueError('Restored raw tar SHA-256 mismatch')
    return result['sha256']
