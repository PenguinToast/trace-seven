"""E497. Optional CPU check for the packed ordered actor.

Build bench/rust/actor_guard.rs as a cdylib. Pass an explicit path to that
local build. No simulator, checkpoints or worker code are loaded by Guard.
"""
import ctypes as c
from pathlib import Path

import torch


class Guard:
    """Match actor_speed.inspect, including writers to null destinations."""
    def __init__(self, path: Path):
        library = c.CDLL(str(path.resolve(strict=True)))
        self.inspect = library.actor_guard_v1
        self.inspect.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32, c.c_uint32, c.c_uint32]
        self.inspect.restype = c.c_uint64

    def __call__(self, host, n, b, a):
        if (type(n) is not int or type(b) is not int or type(a) is not int
                or not 0 < n <= 0xffffffff or not 0 < b < 32768 or not 0 < a < 32768
                or host.device.type != 'cpu' or host.dtype != torch.int16 or host.is_neg()
                or host.shape != (n * (4 + 48 + b*32 + a*36),) or not host.is_contiguous()):
            raise ValueError('Invalid packed input')
        result = self.inspect(host.data_ptr(), host.numel(), n, b, a)
        if not result:
            raise ValueError('Invalid local actor link')
        return result & 65535, result >> 16
