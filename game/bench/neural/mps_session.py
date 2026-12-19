"""E520 private Linux MPS v2 comparison. No CUDA or daemon work on import.

In the GPU branch of duplex_worker.run, surround a single phase with
Session(enabled). Give both Popen calls session.environment(env), retaining
start_new_session=True. Call session.admit(procs, folder, deadline) before
wait(), and session.reap(procs) in finally, including partial spawn failure.
Each GPU child calls child_ready(folder, slot, deadline) after CUDA setup.
Record session.proof() *after* closing. Never use this on the CPU path.

See NVIDIA's Legacy MPS interface and Client Early Termination guidance.
All participants must have the same UID and Linux PID namespace. A failed
ownership check deliberately leaves ambiguous resources alone.
"""
import ctypes
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
import uuid as uuids


def _require(ok, reason):
    if not ok:
        raise ValueError('Private MPS: '+reason)


def _pid(value):
    return type(value) is int and value > 1


def _uuid(value):
    _require(isinstance(value, str) and re.fullmatch(
        'GPU-[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}', value), 'expected one full GPU UUID')
    return 'GPU-'+value[4:].lower()


def verify(proof, enabled, uuid=None):
    """Check an archived session, optionally binding it to the sampled GPU."""
    _require(type(enabled) is bool and type(proof) is dict and proof.keys() == {
        'enabled', 'uuid', 'daemon', 'server', 'clients', 'children', 'closed'}
        and proof['enabled'] is enabled and proof['closed'] is True, 'wrong or unfinished phase')
    device = _uuid(proof['uuid'])
    _require(uuid is None or device == _uuid(uuid), 'wrong device')
    children, clients = proof['children'], proof['clients']
    _require(type(children) is list and len(children) == 2 and type(clients) is list
             and all(map(_pid, clients)), 'wrong client count')
    for i, row in enumerate(children):
        _require(type(row) is dict and row.keys() == {'slot', 'pid', 'uuid', 'mps', 'driver', 'sms'}
                 and type(row['slot']) is int and row['slot'] == i and _pid(row['pid'])
                 and _uuid(row['uuid']) == device and type(row['mps']) is int and row['mps'] == int(enabled)
                 and all(type(row[k]) is int and row[k] > 0 and row[k] == children[0][k]
                         for k in ('driver', 'sms')), 'invalid child CUDA evidence')
    ids = sorted(r['pid'] for r in children)
    control, server = proof['daemon'], proof['server']
    _require(ids[0] != ids[1] and clients == (ids if enabled else []), 'unmatched client PIDs')
    if enabled:
        _require(_pid(control) and _pid(server) and len({control, server, *ids}) == 4,
                 'invalid controller or server PID')
    else:
        _require(control is server is None, 'unexpected daemon in control')
    return proof


def _device():
    """Read the actual current CUDA context, including CU_DEVICE_ATTRIBUTE_MPS_ENABLED."""
    import torch
    torch.cuda.synchronize()
    driver = ctypes.CDLL('libcuda.so.1')
    dev, uid = ctypes.c_int(), (ctypes.c_ubyte * 16)()

    def call(fn, *args):
        code = fn(*args)
        _require(code == 0, f'{fn.__name__} failed ({code})')

    def integer(fn, *args):
        value = ctypes.c_int()
        call(fn, ctypes.byref(value), *args)
        return value.value

    call(driver.cuCtxGetDevice, ctypes.byref(dev))
    call(driver.cuDeviceGetUuid_v2, ctypes.byref(uid), dev)
    return dict(uuid='GPU-'+str(uuids.UUID(bytes=bytes(uid))),
                mps=integer(driver.cuDeviceGetAttribute, 133, dev),
                sms=integer(driver.cuDeviceGetAttribute, 16, dev),
                driver=integer(driver.cuDriverGetVersion))


def child_ready(folder, slot, deadline):
    """Do not enter training until the coordinator has identified both live clients."""
    _require(type(slot) is int and slot in (0, 1), 'invalid child slot')
    root = Path(folder)
    abort = Path(os.environ['CUDA_MPS_PIPE_DIRECTORY']).parent/'abort'
    row = dict(slot=slot, pid=os.getpid(), **_device())
    path = root/f'mps-{slot}.json'
    with path.open('x') as out:
        json.dump(row, out)
    path.with_suffix('.ready').touch(exist_ok=False)
    limit = min(deadline, time.monotonic()+120)
    while not (root/'mps-go').exists():
        _require(not abort.exists(), 'admission cancelled')
        if time.monotonic() >= limit:
            raise TimeoutError('MPS admission deadline')
        time.sleep(.02)


def _directory(path):
    st = path.lstat()
    _require(stat.S_ISDIR(st.st_mode) and st.st_uid == os.geteuid() and not st.st_mode & 0o077,
             'unowned or exposed private directory')
    return st.st_dev, st.st_ino


def _identity(pid):
    """Bind numeric PIDs to a process incarnation in the coordinator namespace."""
    _require(_pid(pid), 'invalid PID')
    path = Path('/proc')/str(pid)
    _require(path.stat().st_uid == os.geteuid() and (path/'ns/pid').samefile('/proc/self/ns/pid'),
             'different user or PID namespace')
    # The parenthesized comm field may itself contain spaces or parentheses.
    fields = (path/'stat').read_text().rsplit(')', 1)[1].split()
    return int(fields[1]), int(fields[19])  # PPID, starttime in ticks


def _live_child(proc):
    _require(_identity(proc.pid)[0] == os.getpid() and os.getpgid(proc.pid) == proc.pid
             and os.getsid(proc.pid) == proc.pid, 'unexpected training child or process group')


def _pids(output):
    items = output.split()
    _require(all(re.fullmatch('[1-9][0-9]*', s) and _pid(int(s)) for s in items)
             and len(set(items)) == len(items), 'unexpected control response')
    return sorted(map(int, items))


class Session:
    """Own exactly one disposable GPU phase. The default MPS endpoint is never queried."""
    def __init__(self, enabled):
        _require(type(enabled) is bool, 'explicit arm required')
        self.enabled = enabled
        self.daemon = self.server = self.children = self.folder = self.root = None
        self.clients = []
        self.closed = self.reaped = self.admitted = False

    def environment(self, env):
        """Produce a copy for just this phase, rejecting changes of the worker mask."""
        _require(self.root is not None and not self.closed and not self.admitted
                 and _uuid(env.get('CUDA_VISIBLE_DEVICES')) == self.uuid, 'changed GPU mask or phase')
        self._paths()
        clean = {k: v for k, v in env.items() if not k.startswith('CUDA_MPS_')}
        return dict(clean, CUDA_MPS_PIPE_DIRECTORY=str(self.pipe), CUDA_MPS_LOG_DIRECTORY=str(self.log))

    def __enter__(self):
        _require(self.root is None and sys.platform == 'linux', 'expected a fresh Linux session')
        self.uuid = _uuid(os.environ.get('CUDA_VISIBLE_DEVICES'))
        self.root = Path(tempfile.mkdtemp(prefix='t7m-', dir='/tmp'))
        self.pipe, self.log = self.root/'pipe', self.root/'log'
        self.dirs = {self.root: _directory(self.root)}
        try:
            if self.enabled:
                self._start()
            return self
        except BaseException:
            # No client has been given the private environment yet. A failed
            # startup may have no PID file, so use only the foreground handle.
            if self.daemon is not None and self.daemon.poll() is None:
                self.daemon.terminate()
                self.daemon.wait(timeout=5)
            self._remove()
            raise

    def _start(self):
        for path in (self.pipe, self.log):
            path.mkdir(mode=0o700)
            self.dirs[path] = _directory(path)
        # dual_queue places the package directory first in PATH. Resolve MPS
        # only from system locations, including for the implicit server.
        system = '/usr/bin:/usr/local/nvidia/bin:/usr/local/cuda/bin:/usr/local/bin:/bin'
        self.control = shutil.which('nvidia-cuda-mps-control', path=system)
        self.binary = shutil.which('nvidia-cuda-mps-server', path=system)
        _require(self.control and self.binary, 'MPS binaries unavailable')
        # The CLI needs the driver lookup path and this UUID. Keep inherited
        # shell options, default MPS endpoints and credentials out of it.
        self.env = self.environment(dict(PATH=system, LC_ALL='C', CUDA_VISIBLE_DEVICES=self.uuid,
                                         LD_LIBRARY_PATH=os.environ.get('LD_LIBRARY_PATH', '')))
        self.daemon = subprocess.Popen([self.control, '-f'], start_new_session=True, env=self.env,
                                       stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.pidfile = self.pipe/'nvidia-cuda-mps-control.pid'
        deadline = time.monotonic()+15
        while not self.pidfile.exists() or not self.pidfile.stat().st_size:
            _require(self.daemon.poll() is None, 'foreground daemon exited during startup')
            if time.monotonic() >= deadline:
                raise TimeoutError('Private MPS controller startup')
            time.sleep(.05)
        self._owner()

    def _paths(self):
        _require(all(_directory(p) == identity for p, identity in self.dirs.items()),
                 'private directory changed')

    def _owner(self):
        self._paths()
        _require(self.enabled and self.daemon.poll() is None and stat.S_ISREG(self.pidfile.lstat().st_mode)
                 and self.pidfile.read_text().strip() == str(self.daemon.pid),
                 'unverified foreground daemon')
        _live_child(self.daemon)

    def _query(self, command):
        self._owner()
        result = subprocess.run([self.control], env=self.env, input=command+'\n', capture_output=True,
                                text=True, timeout=5, check=True)
        _require(not result.stderr.strip(), 'MPS control error')
        return result.stdout.strip()

    def _members(self):
        ids = _pids(self._query('get_server_list'))
        if not ids:
            return []
        _require(len(ids) == 1 and self.server in (None, ids[0]), 'unknown or replaced MPS server')
        pid = ids[0]
        identity = _identity(pid)
        _require((Path('/proc')/str(pid)/'exe').samefile(self.binary)
                 and (self.server is None or identity == self.server_identity), 'server identity changed')
        self.server, self.server_identity = pid, identity
        return _pids(self._query(f'get_client_list {pid}'))

    def admit(self, procs, folder, deadline):
        """Pause both children after CUDA initialization, before any actual work."""
        _require(self.folder is None and len(procs) == 2, 'expected two new clients')
        self.folder = Path(folder)
        paths = [self.folder/f'mps-{i}.json' for i in range(2)]
        limit = min(deadline, time.monotonic()+120)
        while not all(p.with_suffix('.ready').exists() for p in paths):
            _require(all(p.poll() is None for p in procs), 'client exited during admission')
            if time.monotonic() >= limit:
                raise TimeoutError('MPS client startup')
            time.sleep(.02)
        self.children = [json.loads(p.read_bytes()) for p in paths]
        for proc, row in zip(procs, self.children, strict=True):
            _require(proc.poll() is None and row['pid'] == proc.pid, 'child PID mismatch')
            _live_child(proc)
        if self.enabled:
            self.clients = self._members()
            _require(self.server and self._query(f'get_server_status {self.server}') == 'ACTIVE',
                     'MPS server is not active')
        verify(self._record(True), self.enabled, self.uuid)
        self.procs = tuple(procs)
        (self.folder/'mps-go').touch(exist_ok=False)
        self.admitted = True

    def reap(self, procs):
        """Run instead of the duplex SIGKILL loop, including after partial startup."""
        _require(not self.reaped and not self.closed and len(procs) <= 2
                 and (not self.admitted or tuple(procs) == self.procs), 'invalid reap')
        if not self.admitted:
            # The second Popen can fail even before admit() has a folder.
            self._paths()
            (self.root/'abort').touch(exist_ok=False)
            for p in procs:
                try:
                    p.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    pass
        for p in procs:
            if p.poll() is None:
                _live_child(p)
                if self.enabled:
                    members = self._members()
                    _require(p.pid in members and set(members) <= {proc.pid for proc in procs},
                             'cannot safely terminate an unverified client')
                    # A successful control reply is required, even if the
                    # command-line utility itself exited with status zero.
                    _require(self._query(f'terminate_client {self.server} {p.pid}') == '0',
                             'GPU work termination failed')
                if p.poll() is None:
                    try:
                        os.killpg(p.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
            p.wait(timeout=5)
        self.reaped = self.admitted and all(p.returncode == 0 for p in procs)

    def _remove(self):
        self._paths()
        shutil.rmtree(self.root)

    def __exit__(self, typ, value, traceback):
        if self.enabled:
            # Never quit a daemon with an unknown server or a connected
            # client. Allow a short delay for normal client disconnection.
            deadline = time.monotonic()+5
            while self._members():
                if time.monotonic() >= deadline:
                    raise TimeoutError('Refusing to close MPS with live clients')
                time.sleep(.1)
            self._query('quit')
            _require(self.daemon.wait(timeout=5) == 0, 'controller shutdown failed')
        self._remove()
        self.closed = typ is None and self.reaped

    def _record(self, closed):
        return dict(enabled=self.enabled, uuid=self.uuid, daemon=self.daemon.pid if self.daemon else None,
                    server=self.server, clients=self.clients, children=self.children, closed=closed)

    def proof(self):
        """Only a cleanly stopped session can supply terminal evidence."""
        return verify(self._record(self.closed), self.enabled)
