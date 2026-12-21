"""E917. Compare original inbox counting with isolated fused Rust staging."""
import ctypes as ct
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peak_fusion as subject


def check(path):
    import numpy as np
    import stream_epoch
    import streaming_resident as stream

    subject.probe(path)
    run, free = stream._bindings(path)
    read = subject.reader(path)
    verify = subject.require

    def row(links):
        n = len(links)
        raw = np.zeros(52+33*n+36, dtype=np.int16)
        raw[:3] = n, 1, 0
        board = raw[52:52+32*n].reshape(n, 32)
        board[:, 1] = 11
        board[:, 20:22] = links
        raw[52+32*n+1:52+32*n+4] = (5, 1, 2)
        raw[-n:] = -1
        return raw

    def trial(seats, expected):
        lengths = np.array([len(s) for s in seats], dtype=np.uintp)
        desc = np.array([(r.ctypes.data, r.size) for s in seats for r in s], dtype=np.uintp)
        if expected is not None:
            ordinary = stream_epoch.peaks([SimpleNamespace(rows=s) for s in seats])
            verify(ordinary == expected, 'Wrong reference maxima')
        for width in (1, 2, 32, 256):
            view = stream._View()
            view.blocks = 91
            handle = run(desc, len(desc), lengths, len(lengths), width, ct.byref(view))
            counts = (ct.c_size_t * 2)(99, 98)
            try:
                if expected is None:
                    verify(not handle and bytes(view) == bytes(stream._View()), 'Published malformed rows')
                    verify(read(handle, counts) == 0 and list(counts) == [99, 98], 'Published invalid counts')
                else:
                    verify(handle and read(handle, counts) == 1 and list(counts) == expected,
                           'Fused maxima differ from reference')
                    verify(read(handle, None) == 0, 'Accepted null output')
            finally:
                free(handle)

    empty = row([(0, 0)]*4)
    # Duplicate senders are counted individually. A null link delivers to self.
    a = row([(0, 2), (1, 0), (1, 0), (1, 3)])
    b = row([(2, 0), (0, 1), (0, 1), (0, 1)])
    trial([[a]*17], [4, 2])
    trial([[b]*16], [2, 4])
    # Cross the reference's 1024-row cut and the native 32-block cut.
    trial([[a]+[empty]*512, [empty]*511+[b], [empty]], [4, 4])
    trial([[b]+[empty]*512, [empty]*511+[a], [empty]], [4, 4])
    # Explicit self is one delivery, not two. No previous owner's peak survives.
    trial([[row([(1, 0), (2, 2), (3, 0), (4, 4)]), empty]], [1, 1])
    for bad in ((-1, 0), (0, 3)):
        trial([[a]*512, [row([(0, 0), bad])]], None)


class TestPeaks(unittest.TestCase):
    def test_original_rows_and_chunk_ownership(self):
        with tempfile.TemporaryDirectory(prefix='e917-test-') as tmp:
            path = subject.build(Path(tmp).resolve()/'fused', True, tests=True)
            # The child releases the DLL before the parent removes scratch.
            env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1',
                       MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')
            subprocess.run([sys.executable, '-IB', __file__, '--probe', path], env=env, check=True)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--probe']:
        check(Path(sys.argv[2]))
    else:
        unittest.main()
