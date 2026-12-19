"""Validate and stage raw compact frames with the local frame_pack Rust library."""
import ctypes as ct
from pathlib import Path
import sys

import torch

import native
from model import COMPACT_PROFILES, STATE


_LIMIT = 1 << 29


class FramePacker:
    """One reusable staging allocation. Views expire on the next pack.

    `games` counts original histories, `ordinals` maps local retry IDs back
    to those originals. Pass a trusted, locally compiled library only.
    """

    def __init__(self, library, games, cards, *, profile, shadow, ordinals=None, max_bytes=_LIMIT, pin_memory=False):
        if (sys.byteorder != 'little' or STATE != 48 or profile not in COMPACT_PROFILES
                or type(shadow) is not bool or type(games) is not int or not 0 < games <= 1 << 24
                or type(cards) is not int or not 0 < cards <= 32767
                or type(max_bytes) is not int or not 0 < max_bytes <= _LIMIT or max_bytes % 2):
            raise ValueError('Invalid compact pack configuration')
        ids = range(games) if ordinals is None else tuple(ordinals)
        if (not 0 < len(ids) <= games or any(type(i) is not int or not 0 <= i < games for i in ids)
                or len(set(ids)) != len(ids)):
            raise ValueError('Invalid local-to-original game mapping')
        self._ids = (ct.c_uint32 * len(ids))(*ids)
        self._flags = 2 * shadow + profile.endswith('-pass')
        self._magic = native.POLICY_MAGIC + 4 * (int(profile.split('-')[2]) - 2) + self._flags
        self._games, self._cards, self._limit = games, cards, max_bytes
        self._dims = (ct.c_uint32 * 2)()
        self._fn = ct.CDLL(str(Path(library).resolve())).compact_pack
        word = ct.c_uint32
        self._fn.argtypes = (ct.c_char_p, ct.c_size_t, word, word, word, ct.POINTER(word),
                             word, word, word, ct.c_void_p, ct.c_size_t, ct.POINTER(word))
        self._fn.restype = ct.c_int64
        self._pin_memory = pin_memory
        self._host = torch.zeros(0, dtype=torch.int16)
        self.shape = (0, 0, 0)

    def stage(self, header, body):
        """Validate and stage a nonempty frame, excluding all labels and metadata."""
        if type(header) is not bytes or len(header) != native.HEADER.size or type(body) is not bytes:
            raise ValueError('Expected immutable wire header and body')
        magic, size, n, done = native.HEADER.unpack(header)
        if magic != self._magic or size != len(body) or size > _LIMIT or not n:
            raise ValueError('Invalid compact driver header')
        while True:
            host = self._host
            capacity = 2 * host.numel()
            required = self._fn(body, size, n, done, self._flags, self._ids, len(self._ids),
                                self._games, self._cards, host.data_ptr(), capacity, self._dims)
            if required == -2 or required > self._limit:
                raise ValueError('Padded frame exceeds byte limit')
            if required <= 0:
                raise ValueError('Invalid compact driver body')
            if required <= capacity:
                break
            allocation = min(self._limit, 1 << (required - 1).bit_length())
            self._host = torch.zeros(allocation // 2, dtype=torch.int16, pin_memory=self._pin_memory)
        self.shape = n, *self._dims
        return host[:required // 2]

    def pack(self, header, body):
        """Include the same CPU tensor views and widening as Forward._pack."""
        raw = self.stage(header, body)
        n, b, a = self.shape
        split = STATE + b * 32
        slots = raw[:4*n].view(torch.int64)
        x = raw[4*n:].view(n, split + a * 36).int()
        return (x[:, :STATE], x[:, STATE:split].view(n, b, 32), x[:, split:].view(n, a, 36)), slots
