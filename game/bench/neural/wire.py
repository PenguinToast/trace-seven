"""Read the offline simulator's JSON or binary replies. Job indices stay worker-local."""
import base64
import json
from struct import Struct

PREFIX = Struct('<I4s')
HEADER = Struct('<II')
REQUEST = Struct('<IIH')
SIDES = ('corp', 'runner')
PILOTS = ('net', 'past')

# NRW2 is specific to full v2. Sizes here are bytes, not int16 words.
_LIVE = Struct('<5h')
_HEAD, _PIECE, _ACTION = 2 * (4 + 48), 2 * 32, 2 * 36


def words(value):
    """Both transports carry the same packed little-endian int16 data."""
    import numpy as np
    return np.frombuffer(base64.b64decode(value) if isinstance(value, str) else value, dtype='<i2')


def _read(stream, size, eof=False):
    data = stream.read(size)
    if len(data) == size or (not data and eof):
        return data
    # Buffered Popen pipes usually read exactly size bytes. Raw pipes can
    # return partial frames even while the peer is still writing.
    parts = [data]
    size -= len(data)
    while size:
        chunk = stream.read(size)
        if not chunk:
            raise EOFError('Truncated simulator frame')
        parts.append(chunk)
        size -= len(chunk)
    return b''.join(parts)


def _restore(prefixes, job, side, row):
    """Restore the canonical live row, including a fresh all-unknown label tail."""
    if len(row) < _HEAD + _PIECE:
        raise ValueError('Truncated registration frame')
    b, a, answer, result, seat = _LIVE.unpack_from(row)
    size = _HEAD + b * _PIECE + a * _ACTION
    if b <= 0 or a <= 0 or seat != side or answer != -1 or result != 0:
        raise ValueError('Invalid live observation header')
    saved = prefixes.get(job)
    if saved is None:
        if len(row) != size:
            raise ValueError('Missing first registration')
        # Both zones are sorted print/count pairs, never hand or deck order.
        # Retain only their bytes, not the entire first worker response.
        pos = _HEAD
        end = pos + b * _PIECE
        for zone in (1, 2):
            last = 0
            while pos < end:
                card, which, site, position, copies = _LIVE.unpack_from(row, pos)
                if which != zone:
                    break
                if card <= last or site or position or copies < 1 or any(row[pos+10:pos+_PIECE]):
                    raise ValueError('Invalid registration row')
                last = card
                pos += _PIECE
            if not last:
                raise ValueError('Missing registered deck')
        if pos >= end or _LIVE.unpack_from(row, pos)[1] != 3:
            raise ValueError('Missing Corp identity after registration')
        prefixes[job] = bytes(row[_HEAD:pos])
        return b''.join((row, b'\xff\xff' * b))
    if (len(row) + len(saved) != size or b * _PIECE <= len(saved)
            or _LIVE.unpack_from(row, _HEAD)[1] != 3):
        raise ValueError('Unexpected registration or dynamic board length')
    return b''.join((row[:_HEAD], saved, row[_HEAD:], b'\xff\xff' * b))


def read_reply(stream, binary=False, prefixes=None):
    if not binary:
        if prefixes is not None:
            raise ValueError('Registration prefix transport requires binary frames')
        line = stream.readline()
        return json.loads(line) if line else None
    prefix = _read(stream, PREFIX.size, eof=True)
    if not prefix:
        return None
    size, magic = PREFIX.unpack(prefix)
    if magic != (b'NRW1' if prefixes is None else b'NRW2') or size < HEADER.size:
        raise ValueError('Invalid simulator frame header')
    data = memoryview(_read(stream, size))
    count, meta = HEADER.unpack_from(data)
    at = HEADER.size
    batch = []
    for _ in range(count):
        if at + REQUEST.size > size:
            raise ValueError('Missing simulator request')
        job, length, flags = REQUEST.unpack_from(data, at)
        at += REQUEST.size
        if flags > 3 or not length or length % 2 or at + length > size:
            raise ValueError('Invalid simulator row')
        row = data[at:at+length]
        if prefixes is not None:
            row = _restore(prefixes, job, flags & 1, row)
        batch.append(dict(i=job, side=SIDES[flags & 1], pilot=PILOTS[flags >> 1], row=row))
        at += length
    results = []
    if meta:
        if at + meta > size:
            raise ValueError('Truncated simulator results')
        results = json.loads(data[at:at+meta].tobytes())
        at += meta
        for result in results:
            if prefixes is not None:
                prefixes.pop(result['i'], None)  # Scripted games need no prefix.
            if 'targets' in result:
                corp, runner = result['targets']
                if min(corp, runner) < 0 or corp % 2 or runner % 2 or at + corp + runner > size:
                    raise ValueError('Invalid simulator targets')
                result['targets'] = dict(corp=data[at:at+corp], runner=data[at+corp:at+corp+runner])
                at += corp + runner
    if at != size:
        raise ValueError('Unexpected trailing simulator data')
    return dict(batch=batch, results=results)
