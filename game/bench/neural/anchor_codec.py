"""E1010. Bound historical-policy memory embedded in a learner checkpoint.

The checkpoint and ready marker still identify the *uncompressed* snapshot.
The frame checksum additionally covers every stored byte, including unused
bits in the last DEFLATE block. Decode exactly one complete zlib stream.
"""
from hashlib import sha256
from struct import Struct
import zlib


MAX_PAYLOAD = 96 << 20
MAX_FRAME = 32 << 20
_HEADER = Struct('<4sI32s')
_MAGIC = b'A10Z'


def _deflate(source):
    writer = zlib.compressobj(level=1)
    block = 1 << 20
    for pos in range(0, len(source), block):
        yield writer.compress(source[pos:pos+block])
    yield writer.flush()


def encode(payload: bytes) -> bytes:
    if type(payload) is not bytes or len(payload) > MAX_PAYLOAD:
        raise ValueError('Invalid history payload')
    # Stop early on incompressible input. Never accumulate a full second
    # uncompressed snapshot in the encoder.
    pieces = [b'']
    size = _HEADER.size
    checksum = sha256()
    for piece in _deflate(memoryview(payload)):
        size += len(piece)
        if size >= MAX_FRAME:
            raise ValueError('History frame exceeds checkpoint budget')
        checksum.update(piece)
        pieces.append(piece)
    pieces[0] = _HEADER.pack(_MAGIC, len(payload), checksum.digest())
    return b''.join(pieces)


def decode(raw: bytes) -> bytes:
    if type(raw) is not bytes or not _HEADER.size < len(raw) < MAX_FRAME:
        raise ValueError('Invalid history frame')
    magic, length, expected = _HEADER.unpack_from(raw)
    stream = memoryview(raw)[_HEADER.size:]
    if magic != _MAGIC or length > MAX_PAYLOAD or sha256(stream).digest() != expected:
        raise ValueError('Invalid history header or checksum')
    reader = zlib.decompressobj()
    try:
        payload = reader.decompress(stream, length + 1)
    except zlib.error as exc:
        raise ValueError('Invalid compressed history') from exc
    if len(payload) != length or not reader.eof or reader.unused_data or reader.unconsumed_tail:
        raise ValueError('Incomplete, oversized or trailing history data')
    return payload
