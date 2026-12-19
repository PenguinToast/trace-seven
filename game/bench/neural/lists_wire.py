"""Reassemble shadow-policy observations that omit repeated deck registrations.

Each instance belongs to one native stream. The driver still validates the
reconstructed compact row and hashes it together with the sampled answer.
"""
from struct import Struct


MAGIC_OFFSET = 0x10000
_HEAD = 52 * 2
_FACE = Struct('<hhih54s')  # print, zone, two empty slots, copies, remaining slots
_PAIR = Struct('<hh')
_EMPTY = bytes(54)


def _registration(data, board):
    zone = 0
    for pos in range(_HEAD, _HEAD + board * _FACE.size, _FACE.size):
        card, kind, empty, count, rest = _FACE.unpack_from(data, pos)
        if kind == 3 and card > 0 and zone == 2:
            return data[_HEAD:pos]  # Own only the immutable public prefix.
        if (card <= 0 or kind not in (1, 2) or not zone <= kind <= zone+1
                or empty or count <= 0 or rest != _EMPTY):
            break
        zone = kind
    raise ValueError('Expected Corp and Runner registrations followed by the Corp identity')


class Registrations:
    def __init__(self):
        self._prefix = {}

    def retire(self, deal):
        del self._prefix[deal]

    def read(self, buf, offset, deal, count):
        """Return full immutable row bytes and the physical next frame offset."""
        prefix = self._prefix.get(deal, b'')
        end = offset + count*2 - len(prefix)
        if offset < 0 or end > len(buf) or end-offset < _HEAD + _FACE.size:
            raise ValueError('Incomplete registration-compressed observation')
        board, actions = _PAIR.unpack_from(buf, offset)
        if (board*_FACE.size <= len(prefix) or actions < 1
                or count != 52 + board*33 + actions*36):
            raise ValueError('Invalid registration-compressed dimensions')
        if not prefix:
            data = bytes(buf[offset:end])
            self._prefix[deal] = _registration(data, board)
        else:
            pos = offset + _HEAD
            card, zone = _PAIR.unpack_from(buf, pos)
            if card <= 0 or zone != 3:
                raise ValueError('Expected the Corp identity after omitted registrations')
            frame = memoryview(buf)
            data = b''.join((frame[offset:pos], prefix, frame[pos:end]))
        return data, end
