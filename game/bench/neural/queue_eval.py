"""E488. Replay E474 on the two original E449 devices, one job per GPU.

Stage this file beside paired_panels.py outside the unchanged E449 SOURCE.
Include that tree, PAST and bun in the pinned inputs. Both jobs specify the
same fresh --token and --order. Only the five named weights per job come
from the retained deployment. No checkpoint is an output of this replay.
"""
import argparse
from contextlib import contextmanager, suppress
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import select
import shutil
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import paired_panels as panels
from paired_panels import require


ADAPTER = 'b9a5ad470df99b58840d2302c7fe40eb3d1dc6cc861377f10f59bba310cc0d97'
LAUNCH = 'dacd5e08658e86abb05aad761d33d09e02d2be1faf45661ccd53322880426af2'
JOBS = ('window-a', 'window-b')
DEVICES = ('GPU-67f4689e-7f3e-16b1-d0f2-c931db701b70', 'GPU-792906df-f68c-42ba-376b-270db881fd73')
ORDERS = {'serial-first': ('serial', 'paired'), 'paired-first': ('paired', 'serial')}
MODE_TIMEOUT = 1800
BARRIER_TIMEOUT = 300


def original(slot):
    """Same directory derivation as dual_queue.directory_for, no cloud imports."""
    return Path('/tmp/trace7-' + sha256(f'{LAUNCH}/{slot}'.encode()).hexdigest()[:24])


def validate(slot, token, order):
    require(type(slot) is int and slot in (0, 1) and order in ORDERS
            and re.fullmatch('[0-9a-f]{32}', token), 'Invalid dual panel request')
    expected = dict(CUDA_VISIBLE_DEVICES=DEVICES[slot], CUBLAS_WORKSPACE_CONFIG=':4096:8',
                    OMP_NUM_THREADS='2', MKL_NUM_THREADS='2')
    require(all(os.getenv(k) == v for k, v in expected.items()), 'Changed device or environment')
    require(shutil.which('bun') == str(Path.cwd()/'bun') and not Path('bun').is_symlink()
            and Path(panels.__file__).resolve() == HERE/'paired_panels.py'
            and panels.file_hash(HERE/'paired_panels.py') == ADAPTER, 'Changed runtime or adapter')


def read_regular(path, limit):
    """Bound reads before copying from the old deployment. Never load a model here."""
    require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Aliased input')
    flags = os.O_RDONLY | getattr(os, 'O_NOFOLLOW', 0) | getattr(os, 'O_NONBLOCK', 0)
    with os.fdopen(os.open(path, flags), 'rb') as stream:
        info = os.fstat(stream.fileno())
        require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= limit, 'Invalid input')
        data = stream.read(info.st_size + 1)
        require(len(data) == info.st_size and os.path.samestat(info, path.stat()), 'Changed input')
        return data


def stage(temp, slot, old):
    job = JOBS[slot]
    require(not any(old.glob('active*')) and read_regular(old/'reports'/(job+'.exit'), 16) == b'0\n',
            'E449 lane still active or unsuccessful')
    weights = dict(zip(panels.PATHS.values(), panels.WEIGHTS[job], strict=True))
    base = temp/'serial'
    source = base/panels.SOURCE
    require(panels.SOURCE.resolve(strict=True) == Path.cwd()/panels.SOURCE, 'Aliased source')
    shutil.copytree(panels.SOURCE, source, symlinks=True)
    require(not any(p.is_symlink() for p in source.rglob('*')), 'Unexpected source link')
    past = base/panels.PAST
    past.parent.mkdir(parents=True)
    past.write_bytes(read_regular(panels.PAST, 64 << 20))
    for name, expected in weights.items():
        data = read_regular(old/'.neural'/job/name, 64 << 20)
        require(sha256(data).hexdigest() == expected, 'Wrong E449 checkpoint '+name)
        path = base/'.neural'/job/name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    # Copy before a single control or candidate game can be generated.
    shutil.copytree(base, temp/'paired')
    # The adapter also rechecks these pins on every child admission and exit.
    cwd = Path.cwd()
    try:
        for mode in ORDERS['serial-first']:
            os.chdir(temp/mode)
            panels.inputs(job)
    finally:
        os.chdir(cwd)
    return weights


def remaining(deadline):
    wait = deadline - time.monotonic()
    if wait <= 0:
        raise TimeoutError('Dual evaluation deadline expired')
    return wait


@contextmanager
def connect(slot, token):
    """A Linux abstract socket cannot leave a stale barrier after a failed attempt."""
    address = '\0trace7-e488-' + token
    deadline = time.monotonic() + BARRIER_TIMEOUT
    with socket.socket(socket.AF_UNIX) as sock:
        if slot == 0:
            sock.bind(address)
            sock.listen(1)
            sock.settimeout(remaining(deadline))
            peer, _ = sock.accept()
            with peer:
                yield peer
        else:
            while True:
                sock.settimeout(remaining(deadline))
                try:
                    sock.connect(address)
                    break
                except ConnectionRefusedError:
                    time.sleep(.2)
            yield sock


def barrier(peer, slot, token, order, phase):
    # Bind each boundary to both expected jobs, including the final drain.
    def packet(index):
        return sha256(f'{token}/{order}/{phase}/{index}/{DEVICES[index]}/{ADAPTER}'.encode()).digest()

    deadline = time.monotonic() + BARRIER_TIMEOUT
    peer.settimeout(remaining(deadline))
    peer.sendall(packet(slot))
    expected = packet(1-slot)
    received = b''
    while len(received) < len(expected):
        peer.settimeout(remaining(deadline))
        data = peer.recv(len(expected)-len(received))
        require(data, 'Peer exited before the barrier')
        received += data
    require(received == expected, 'Mismatched dual evaluation boundary')


def execute(peer, workspace, job, mode):
    """Limit the entire fresh interpreter group, including the Bun workers."""
    command = [sys.executable, '-IB', str(HERE/'paired_panels.py'), mode, job]
    deadline = time.monotonic() + MODE_TIMEOUT
    child = subprocess.Popen(command, cwd=workspace, start_new_session=True)
    try:
        while child.poll() is None:
            # Nonempty data is the next rendezvous. Leave it for barrier().
            if select.select([peer], [], [], 0)[0]:
                require(peer.recv(1, socket.MSG_PEEK), 'Peer failed during replay')
            with suppress(subprocess.TimeoutExpired):
                child.wait(timeout=min(1., remaining(deadline)))
        require(child.returncode == 0, 'Failed '+mode+' replay')
    except BaseException:
        with suppress(ProcessLookupError):
            os.killpg(child.pid, signal.SIGKILL)
        child.wait(timeout=10)
        raise


def export(workspace, job, mode, dest):
    proof, _ = panels.evidence(workspace, job, mode)
    root = workspace/'.neural'/job
    cache = root.with_name(job+'-controls')/'dev'
    # Match verify_rows' read() interface. Exclude weights and training files.
    names = ['panel-clock.json', *(k+'/clock.json' for k in panels.PATHS),
             *(f'{k}/{r}.{ext}' for k in panels.PATHS for r in panels.RIVALS for ext in ('log', 'jsonl'))]
    files = {name: root/name for name in names}
    for key, _ in proof['caches'].values():
        files[f'cache/{key}.json'] = cache/(key+'.json')
    dest.mkdir()
    for name, path in files.items():
        target = dest/name
        target.parent.mkdir(exist_ok=True)
        with target.open('xb') as f:
            f.write(read_regular(path, 16 << 20))


def run(slot, token, order):
    validate(slot, token, order)
    job = JOBS[slot]
    output = Path('.neural')/('eval-'+'ab'[slot])
    require(output.resolve() == Path.cwd()/output, 'Unsafe evidence directory')
    output.mkdir()
    phases = []
    with tempfile.TemporaryDirectory(prefix='panel-', dir=output.parent.resolve()) as tmp:
        temp = Path(tmp)
        weights = stage(temp, slot, original(slot))
        with connect(slot, token) as peer:
            for mode in ORDERS[order]:
                phase = dict(mode=mode, arrived=time.monotonic())
                barrier(peer, slot, token, order, mode)
                phase.update(start=time.monotonic(), unix_start=time.time())
                execute(peer, temp/mode, job, mode)
                phase.update(end=time.monotonic(), unix_end=time.time())
                phases.append(phase)
                export(temp/mode, job, mode, output/mode)
            comparison = panels.compare(job, temp/'serial', temp/'paired')
            barrier(peer, slot, token, order, 'done')
        report = dict(version=1, job=job, slot=slot, device=DEVICES[slot], token=token, order=order,
                      worker=panels.file_hash(Path(__file__)), adapter=ADAPTER, weights=weights,
                      phases=phases, comparison=comparison)
        with (output/'report.json').open('x') as f:
            json.dump(report, f, allow_nan=False)
    return report


if __name__ == '__main__':
    def stop(*_):
        raise SystemExit('Interrupted dual panel replay')

    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--token', required=True)
    parser.add_argument('--order', choices=ORDERS, required=True)
    args = parser.parse_args()
    signal.signal(signal.SIGTERM, stop)
    print(json.dumps(run(args.slot, args.token, args.order), allow_nan=False), flush=True)
