"""E963. Compare four observation transports with full retained, writable trajectories.

Linux only, from operator game/, -IB mapped_transport.py E900_ATTEMPT
--round 151 --delay-ms 0 5. Four balanced orders on four existing actor
updates. No CUDA, live weights, training, online actions or cloud access.
"""
from contextlib import ExitStack
from hashlib import sha256
import argparse
import inspect
import json
import mmap
import os
from pathlib import Path
import signal
from struct import Struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, sleep, thread_time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as promotion
import curve_replay as replay
from dual_report import digest, require
import published_window
import stride_results as stride

BINARY = Path('.neural/map-e963/trace7-sim')
BUILD = '8989d8f02f9756c17acf29fdb2fd1b0e82ea56ba56f3d57bc5811d0d97a79f7c'
CHECK = '982048b8856e97dbd5a711487657b0ad65c9fcf5e23443ff2f8eb67f195a8ff4'
HEADER = Struct('<4I')
MAGIC = 0x37545003 + 31
FLAG = 0x40000
CAP = 16 << 20
ORDERS = ('abcd', 'bdac', 'cadb', 'dcba')
MODES = dict(a='ordinary', b='large', c='direct', d='shared')


def checker():
    """Allow a read-only memoryview. Keep the E944 acceptance tests and receipt format."""
    src = inspect.getsource(replay.check_frames)
    target = r"frame.endswith(b'\xff\xff'*board)"
    require(digest(src.encode()) == CHECK and src.count(target) == 1, 'Changed verifier')
    scope = dict(vars(replay))
    exec(compile(src.replace(target, r"(frame[-2*board:] == b'\xff\xff'*board)"),
                 'E963-check', 'exec'), scope)
    return scope['check_frames']


def batches(attempt, index):
    jobs, course, scripts = stride._inputs(attempt)
    result = []
    for job in jobs:
        name = job['name']
        files, manifest, archive = published_window.read(attempt, job)
        stride._review(files, manifest, job, course, scripts)
        for slot in (0, 1):
            lane = f'lane{slot}'
            key = f'{lane}/{index:04d}'
            raw = files.pop(lane+'-workload.json')
            require(digest(raw) == stride.WORKLOADS[f'{name}-{slot}'], 'Changed schedule')
            expected = json.loads(raw)['rounds'][index]
            marker = manifest['markers'][key]
            work, moves, outcomes, counts = promotion.inputs(
                name, key, marker, files, expected, gates=stride.worker.CROSSOVER)
            require(not counts['recovered'], 'Choose an unrepaired complete primary round')
            result.append((dict(job=name, key=key, archive=archive, marker=marker, **counts),
                           work, moves, outcomes))
        del files
    require(len(result) == len({r[0]['marker'] for r in result}) == 4, 'Missing matched streams')
    return result


def channel(stack, env, *, name='trace7-e963', capacity=CAP):
    import fcntl
    require((name, capacity) in (('trace7-e963', CAP), ('trace7-e974', CAP), ('trace7-e974', 2 << 30)),
            'Unexpected shared capacity')
    fd = os.memfd_create(name, os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
    stack.callback(os.close, fd)
    os.ftruncate(fd, capacity)
    seals = fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_SEAL
    fcntl.fcntl(fd, fcntl.F_ADD_SEALS, seals)
    require(fcntl.fcntl(fd, fcntl.F_GET_SEALS) == seals, 'Unsealed frame capacity')
    env['TRACE7_BODY_FD'] = str(fd)
    return fd, stack.enter_context(mmap.mmap(fd, capacity, access=mmap.ACCESS_WRITE if capacity > CAP else mmap.ACCESS_READ))


class Transport:
    """The borrowed body lasts only up to the next answer.

    All methods retain the exact full body, terminal records included. Pipe
    control arms own bytes then copy for training. Direct fills previously
    allocated CPU pages. Shared copies once, before the child can advance.
    """
    def __init__(self, mode, reader, writer, pool, shared, delay):
        require((mode in MODES.values() or mode == 'append')
                and (shared is not None) == (mode in ('shared', 'append'))
                and (pool is not None) == (mode in ('direct', 'shared', 'append'))
                and (mode != 'append' or pool is shared), 'Bad transport')
        self.mode, self.reader, self.writer = mode, reader, writer
        self.pool, self.shared, self.delay = pool, shared, delay
        self.next_body = self.reply = self.offset = 0
        self.terminal = False
        self.frames = []
        self.replies = sha256()
        self.head_s = self.read_s = self.retain_s = self.delay_s = 0.

    def read(self, length):
        start = perf_counter()
        if not self.next_body:
            require(length == 16 and not self.reply and not self.terminal, 'Early or excess header')
            raw = self.reader.read(16)
            self.head_s += perf_counter()-start
            require(len(raw) == 16, 'Short header')
            magic, size, rows, ended = HEADER.unpack(raw)
            require(magic == MAGIC+FLAG*(2 if self.mode == 'append' else int(self.shared is not None))
                    and 0 < size <= CAP and size % 2 == 0 and rows <= 384 and ended <= 384,
                    'Wrong transport header')
            self.next_body, self.reply, self.terminal = size, 4*rows, rows == 0
            return HEADER.pack(MAGIC, size, rows, ended)
        require(length == self.next_body, 'Mismatched body')
        self.next_body = 0
        end = self.offset+length
        if self.pool is not None:
            require(end <= len(self.pool), 'Retained frame capacity exceeded')
            dest = memoryview(self.pool)[self.offset:end]
        if self.mode == 'direct':
            require(self.reader.readinto(dest) == length, 'Short direct read')
        elif self.mode == 'shared':
            dest[:] = memoryview(self.shared)[:length]
        elif self.mode != 'append':
            body = self.reader.read(length)
            require(len(body) == length, 'Short ordinary read')
        ready = perf_counter()
        self.read_s += ready-start
        if self.pool is None:
            dest = memoryview(bytearray(body))
        self.offset = end
        self.frames.append(dest)
        self.retain_s += perf_counter()-ready
        # The ordinary checker consumes immutable wire bytes. The treatment
        # lends a protected view of the retained block until reply dispatch.
        self.deadline = ready+self.delay
        return dest.toreadonly() if self.pool is not None else memoryview(body)

    def write(self, data):
        require(self.reply and self.reply == len(data) and not self.next_body, 'Wrong reply')
        start = perf_counter()
        if self.deadline > start:
            sleep(self.deadline-start)
        self.delay_s += perf_counter()-start
        require(self.writer.write(data) == len(data), 'Short write')
        self.replies.update(data)
        self.reply = 0

    def flush(self):
        self.writer.flush()

    def proof(self):
        require(self.terminal and not self.next_body and not self.reply, 'Partial replay')
        h = self.replies.copy()
        for frame in self.frames:
            require(not frame.readonly, 'Missing writable retention')
            h.update(len(frame).to_bytes(4, 'little'))
            h.update(frame)
        return h.hexdigest()


def trial(run, batch, mode, threads, delay, pool, check, *, binary=BINARY, pin=BUILD,
          channel_name='trace7-e963', retained=None):
    import fcntl
    import resource

    def child_time():
        c = resource.getrusage(resource.RUSAGE_CHILDREN)
        return c.ru_utime+c.ru_stime

    info, work, choices, outcomes = batch
    require(run.read_bytes() == work and digest(binary.read_bytes()) == pin, 'Changed actor input')
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = str(threads)
    shared, passed = None, ()
    with ExitStack() as stack:
        if mode == 'shared':
            fd, shared = channel(stack, env, name=channel_name)
            passed = (fd,)
        elif mode == 'append':
            fd, shared = retained
            require(shared is pool and len(pool) == 2 << 30 and os.fstat(fd).st_size == len(pool),
                    'Wrong retained allocation')
            env['TRACE7_BODY_FD'] = str(fd)
            passed = (fd,)
        size = (1 << 20) if mode in ('large', 'direct') else 65536
        cpu, rust, start = thread_time(), child_time(), perf_counter()
        with subprocess.Popen([binary, 'shadow-policy', run], env=env, pass_fds=passed,
                              pipesize=size, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
            try:
                require(fcntl.fcntl(child.stdout, fcntl.F_GETPIPE_SZ) == size, 'Unexpected pipe size')
                driver = Transport(mode, child.stdout, child.stdin,
                                   pool if mode in ('direct', 'shared', 'append') else None, shared, delay/1000)
                signal.alarm(120)
                actual = check(driver, driver, choices, outcomes, 384)
                child.stdin.close()
                require(child.wait(timeout=15) == 0 and not child.stdout.read(1), 'Bad simulator exit')
                require(actual == {k: info[k] for k in ('games', 'steps', 'rows', 'passes')}, 'Wrong results')
            except BaseException:
                child.kill()
                raise
            finally:
                signal.alarm(0)
        stats = dict(mode=mode, delay=delay, wall=perf_counter()-start, cpu=thread_time()-cpu,
                     rust=child_time()-rust, head=driver.head_s, receive=driver.read_s,
                     retain=driver.retain_s, sleep=driver.delay_s, frames=len(driver.frames), size=driver.offset)
    # Retained after the view of the writer has been closed. Check all data
    # and framing again outside the timed interval before recycling storage.
    return dict(stats, proof=driver.proof())


def timeout(*_):
    raise TimeoutError('Stalled actor replay')


def run(args):
    signal.signal(signal.SIGALRM, timeout)
    require(0 <= args.round < 240 and 1 <= args.threads <= 8
            and all(0 <= d <= 10 for d in args.delay_ms), 'Invalid replay')
    check = checker()
    data = batches(args.attempt.absolute(), args.round)
    print(json.dumps(dict(sources=[b[0] for b in data], threads=args.threads, build=BUILD)), flush=True)
    with TemporaryDirectory() as tmp, mmap.mmap(-1, 2 << 30) as pool:
        base = perf_counter()
        # Pre-touch once. Charge this as a separate setup expense for the reusable pool.
        pool[::4096] = bytes(len(pool)//4096)
        print(json.dumps(dict(setup=perf_counter()-base, capacity=len(pool))), flush=True)
        proofs = {}
        for i, batch in enumerate(data):
            path = Path(tmp)/'input.json'
            path.write_bytes(batch[1])
            for j, delay in enumerate(args.delay_ms):
                for token in ORDERS[i][::(-1 if j%2 else 1)]:
                    result = trial(path, batch, MODES[token], args.threads, delay, pool, check)
                    require(proofs.setdefault(i, result['proof']) == result['proof'], 'Changed retained trajectory')
                    print(json.dumps(dict(tape=i, **result), allow_nan=False), flush=True)
    require(digest(BINARY.read_bytes()) == BUILD, 'Changed binary during replay')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', type=int, required=True)
    cli.add_argument('--threads', type=int, default=4)
    cli.add_argument('--delay-ms', type=float, nargs='+', default=[0., 5.])
    run(cli.parse_args())
