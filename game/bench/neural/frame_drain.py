"""E938. Compare E929 direct with one native hash-and-copy pass per frame.

From operator game/ on Windows run the linked frame_drain.py a b with the
training Python, -IB and CUDA hidden. This uses its own OpenSSL EVP contexts,
never CPython object layouts. No model, network, deployment or training.
"""
import argparse
from contextlib import ExitStack
import ctypes as c
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from time import perf_counter
from types import FunctionType

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import indexed_batch as prior
from indexed_batch import require, reference

DEALS = 432
EMPTY = 2**32-1
U32 = c.c_uint32
PTR = c.c_void_p


def build(folder):
    path = Path(folder).resolve(strict=True)/'frame_drain.dll'
    subprocess.run(['rustc', '--edition', '2024', '-O', '-C', 'codegen-units=1',
                    '--crate-type', 'cdylib', HERE/'frame_drain.rs', '-o', path],
                   cwd=folder, check=True)
    return path


def bind(lib, key, result, *args):
    fn = getattr(lib, key)
    fn.restype, fn.argtypes = result, list(args)
    return fn


class Library:
    def __init__(self, path):
        import numpy as np
        self.np = np
        openssl = Path(sys.executable).resolve(strict=True).with_name('libcrypto-3.dll')
        crypto = c.PyDLL(str(openssl.resolve(strict=True)))
        self.new = bind(crypto, 'EVP_MD_CTX_new', PTR)
        self.free = bind(crypto, 'EVP_MD_CTX_free', None, PTR)
        self.init = bind(crypto, 'EVP_DigestInit_ex', c.c_int, PTR, PTR, PTR)
        self.copy = bind(crypto, 'EVP_MD_CTX_copy_ex', c.c_int, PTR, PTR)
        self.final = bind(crypto, 'EVP_DigestFinal_ex', c.c_int, PTR, PTR, c.POINTER(c.c_uint))
        self.update = bind(crypto, 'EVP_DigestUpdate', c.c_int, PTR, PTR, c.c_size_t)
        self.sha = bind(crypto, 'EVP_sha256', PTR)()
        require(self.sha, 'SHA-256 unavailable')
        rows = np.ctypeslib.ndpointer(np.int32, ndim=2, flags=('C_CONTIGUOUS', 'ALIGNED'))
        data = np.ctypeslib.ndpointer(np.int16, ndim=1, flags=('C_CONTIGUOUS', 'ALIGNED'))
        self.drain = bind(c.PyDLL(str(path.resolve(strict=True))), 'drain_v1', c.c_int, PTR, c.POINTER(PTR),
                          c.POINTER(U32), data, data, c.c_size_t, rows, c.c_size_t)


class History:
    """The original Driver.send appends one little-endian u32 per move."""
    __slots__ = ('bank', 'i')

    def __init__(self, bank, i):
        self.bank, self.i = bank, i

    def update(self, answer):
        pending, i = self.bank.pending, self.i
        require(self.bank.valid and pending[i] == EMPTY and type(answer) is bytes and len(answer) == 4,
                'Expected one answer')
        value = int.from_bytes(answer, 'little')
        require(value < 32767, 'Invalid reply')
        pending[i] = value

    def digest(self):
        # A completed game has no next observation. Include its last reply
        # on a copy, leaving both intermediate and final reads repeatable.
        bank, i = self.bank, self.i
        api = bank.api
        require(bank.valid and api.copy(bank.scratch, bank.contexts[i]) == 1, 'Cannot copy SHA-256')
        value = bank.pending[i]
        if value != EMPTY:
            require(api.update(bank.scratch, value.to_bytes(4, 'little'), 4) == 1, 'Cannot hash reply')
        out, size = c.create_string_buffer(32), c.c_uint()
        require(api.final(bank.scratch, out, c.byref(size)) == 1 and size.value == 32, 'Cannot finish digest')
        return out.raw


class Bank:
    """One context per game. Never publish or continue a failed partial drain."""
    def __init__(self, api, stack):
        self.api, self.valid = api, False
        self.pending = (U32 * DEALS)(*([EMPTY]*DEALS))
        self.contexts = (PTR * DEALS)()
        self.scratch = api.new()
        require(self.scratch, 'Cannot create SHA-256 copy')
        stack.callback(api.free, self.scratch)
        for i in range(DEALS):
            ctx = self.contexts[i] = api.new()
            require(ctx, 'Cannot create SHA-256 state')
            stack.callback(api.free, ctx)
            require(api.init(ctx, api.sha, None) == 1, 'Cannot initialize SHA-256')
        self.valid = True
        stack.callback(setattr, self, 'valid', False)
        self.staged = None

    def collect(self, driver):
        frame = driver._unhashed
        require(self.valid and type(frame) is prior.Frame and not frame.drained
                and self.staged is None, 'Expected one live frame')
        self.valid = False
        api, meta = self.api, frame.rows
        np = api.np
        require(type(frame.data.obj) is bytes and frame.data.readonly and meta.shape == (len(frame), 8)
                and not meta.flags.writeable and 0 < len(frame) <= 384, 'Unexpected descriptors')
        raw = np.frombuffer(frame.data, '<i2')
        block = np.empty_like(raw)
        require(api.drain(api.update, self.contexts, self.pending, raw, block, raw.nbytes,
                          meta, len(frame)) == 1, 'Native digest or descriptor rejected')
        # Only this private copy can ever receive move and outcome labels.
        self.staged = frame, block
        frame.drained, driver._unhashed = True, []
        self.valid = True

    def retain(self, storage, data, entries):
        require(self.valid and self.staged is not None, 'No checked frame')
        frame, block = self.staged
        require(data.obj is frame.data.obj and len(data) == len(frame.data)
                and entries.shape == frame.rows.shape and entries.strides == frame.rows.strides
                and entries.ctypes.data == frame.rows.ctypes.data, 'Changed descriptor owner')
        meta = entries[:, :6].copy()
        meta.flags.writeable = False
        rows = [block[p:p+n] for p, n in zip(meta[:, 2].tolist(), meta[:, 5].tolist(), strict=True)]
        storage.frames.append((block, meta, rows))
        self.staged = None
        return rows


def assign(api):
    """Keep E900's complete answer validation, trace and write path.

    The sole change writes each validated action as a native u32 directly
    instead of allocating four bytes, calling History.update and decoding
    those same bytes again. The next frame drains that slot exactly once.
    """
    from inspect import getsource
    from textwrap import dedent
    import native

    text = dedent(getsource(native.Driver.send))
    before = "self.hashes[deal].update(int(answer).to_bytes(4, 'little'))"
    require(text.count(before) == 1, 'Unknown send path')
    frozen = api.Driver.send

    def load(src):
        scope = dict(frozen.__globals__)
        exec(compile(src, 'E938-send', 'exec'), scope)
        return scope['send']

    # The repository's native.py differs from the frozen actor in other
    # functions. Check this method in the same global namespace as the tape.
    code = load(text).__code__
    require(all(getattr(code, k) == getattr(frozen.__code__, k)
                for k in ('co_code', 'co_consts', 'co_names', 'co_varnames', 'co_flags')),
            'Different frozen answer path')
    return load(text.replace(before, 'self._answers[deal] = int(answer)'))


def compare(api, lib, methods, arm, *, wrappers=False):
    """Keep E929 capture, alternating order, RNG, packet and game proofs."""
    with ExitStack() as stack:
        states = []
        write_slots = assign(api)

        class Replay(prior.Replay):
            def __init__(self, api, cls, fused, spec):
                super().__init__(api, cls, True, spec)
                states.append(self)
                self.send_s = self.init_s = 0.
                self.fused = fused
                driver = self.driver
                ordinary = driver.send

                def send(w, answers):
                    start = perf_counter()
                    ordinary(w, answers)
                    self.send_s += perf_counter()-start

                driver.send = send
                if fused:
                    start = perf_counter()
                    bank = Bank(lib, stack)
                    driver.hashes = [History(bank, i) for i in range(DEALS)]
                    if not wrappers:
                        driver._answers = bank.pending
                        ordinary = write_slots.__get__(driver)
                    driver.drain_hashes = lambda: bank.collect(driver)

                    class Storage(self.Frames):
                        def retain(self, data, entries):
                            return bank.retain(self, data, entries)

                    self.Frames = Storage
                    self.init_s = perf_counter()-start

        # E929's timed play() is unmodified on both paths. Replace only the
        # two replay constructors in a local function, never live modules.
        records = []

        def collect(raw, **kwargs):
            records.append(json.loads(raw))

        fn = prior.compare
        replay = FunctionType(fn.__code__, dict(fn.__globals__, Replay=Replay, print=collect))
        replay(api, methods, arm)
        require(len(records) == len(states) == 4, 'Missing comparison')
        for r, state in zip(records, states, strict=True):
            # Charge the native path's initialization and both paths' final
            # digest reads, even though E929 excludes them. Send to BytesIO.
            start = perf_counter()
            hashes = b''.join(h.digest() for h in state.driver.hashes)
            finish = perf_counter()-start
            require(reference.digest(hashes) == reference.REFERENCE[arm][1], 'Nonrepeatable digest')
            total = r['total_s']+state.send_s+state.init_s+finish
            print(json.dumps(dict(**r, fused=state.fused, wrappers=wrappers, init_s=state.init_s, send_s=state.send_s,
                                  finish_s=finish, charged_s=total), allow_nan=False), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arms', nargs='+', choices=('a', 'b'))
    parser.add_argument('--wrappers', action='store_true', help='E938 initial per-reply Python adapter')
    args = parser.parse_args()
    require(len(set(args.arms)) == len(args.arms), 'Duplicate arm')
    cpu = reference.limit()
    # Unload the DLL by exiting the child before deleting the private build.
    with tempfile.TemporaryDirectory(prefix='trace7-drain-') as tmp:
        path = build(tmp)
        program = """import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import frame_drain as test
import torch
from compact_packet import HEADER
from stock_upload import Primary
torch.set_num_threads(1)
test.require(test.reference.limit() == int(sys.argv[3]) and not torch.cuda.is_available(), 'Expected one CPU')
api, lib = test.prior.frozen(), test.Library(Path(sys.argv[2]))
direct = test.prior.direct(Primary, torch, HEADER)
for arm in sys.argv[5:]:
    test.compare(api, lib, (direct, direct), arm, wrappers=sys.argv[4] == 'True')"""
        subprocess.run([sys.executable, '-IB', '-c', program, HERE, path, str(cpu), str(args.wrappers), *args.arms], check=True)


if __name__ == '__main__':
    main()
