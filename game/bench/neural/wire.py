"""Read the offline simulator's JSON or binary replies. Job indices stay worker-local."""
import base64
import json
from struct import Struct

PREFIX = Struct('<I4s')
HEADER = Struct('<II')
REQUEST = Struct('<IIH')
SIDES = ('corp', 'runner')
PILOTS = ('net', 'past')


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


def read_reply(stream, binary=False):
    if not binary:
        line = stream.readline()
        return json.loads(line) if line else None
    prefix = _read(stream, PREFIX.size, eof=True)
    if not prefix:
        return None
    size, magic = PREFIX.unpack(prefix)
    if magic != b'NRW1' or size < HEADER.size:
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
        batch.append(dict(i=job, side=SIDES[flags & 1], pilot=PILOTS[flags >> 1], row=data[at:at+length]))
        at += length
    results = []
    if meta:
        if at + meta > size:
            raise ValueError('Truncated simulator results')
        results = json.loads(data[at:at+meta].tobytes())
        at += meta
        for result in results:
            if 'targets' in result:
                corp, runner = result['targets']
                if min(corp, runner) < 0 or corp % 2 or runner % 2 or at + corp + runner > size:
                    raise ValueError('Invalid simulator targets')
                result['targets'] = dict(corp=data[at:at+corp], runner=data[at+corp:at+corp+runner])
                at += corp + runner
    if at != size:
        raise ValueError('Unexpected trailing simulator data')
    return dict(batch=batch, results=results)
