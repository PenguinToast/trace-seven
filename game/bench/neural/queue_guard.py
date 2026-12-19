"""E498. Isolate the host guard on E470's complete 'both' path.

The CPU pilot taps the same packed buffer during ordinary CPU inference.
Both methods see the same frames and all updates require matched routing.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import queue_integrated as base
from queue_integrated import digest, require

LINUX = '07cf640c9045cf9cf2fb477155c25d15b00530887a8e5b24def9b8a80bbf0ac4'
WINDOWS = '2e7c1116db71b6496f472ab58da31c40630ee8221577826c9437c8acda2f5f02'
ARMS = ('python', 'rust')
HEADER = struct.Struct('<IHHHQ')


def order(slot, smoke):
    require(type(slot) is int and slot in (0, 1) and type(smoke) is bool, 'invalid guard order')
    return ARMS[::-1] if slot else ARMS


def binary(smoke):
    path = Path('.neural') / ('actor_guard.dll' if smoke else 'libactor_guard.so')
    require(not path.is_symlink() and digest(path.read_bytes()) == (WINDOWS if smoke else LINUX),
            'wrong guard library')
    return path


class Meter:
    """One per process. Reset counts only after completing each stream."""
    def __init__(self, arm, inspect):
        require(arm in ARMS, 'unknown guard')
        self.arm, self.inspect = arm, inspect
        self.reset()

    def reset(self):
        self.frames = self.rows = self.peak = self.sends = 0
        self.signature = sha256()

    def __call__(self, host, n, b, a):
        peak, sends = self.inspect(host, n, b, a)
        self.frames += 1
        self.rows += n
        self.peak = max(self.peak, peak)
        self.sends += sends
        self.signature.update(HEADER.pack(n, b, a, peak, sends))
        return peak, sends

    def finish(self):
        require(0 < self.frames <= self.rows and self.peak > 0, 'empty guard meter')
        result = dict(guard=self.arm, frames=self.frames, rows=self.rows, peak=self.peak,
                      sends=self.sends, signature=self.signature.hexdigest())
        self.reset()
        return result


def install(args, actor):
    """Only called in E498's disposable training children, before the first update."""
    import actor_speed
    from actor_guard import Guard
    from native_forward import Forward

    smoke = args.device == 'cpu'
    require(args.host_guard in ARMS and (smoke or args.device == 'cuda') and (actor is None) == smoke
            and args.queued_ppo and args.packed_rollout and not isinstance(actor_speed.inspect, Meter),
            'wrong guard configuration')
    path = binary(smoke)
    meter = Meter(args.host_guard, Guard(path) if args.host_guard == 'rust' else actor_speed.inspect)
    if smoke:
        upload = Forward._upload

        def checked(self, host, n, b, a):
            meter(host, n, b, a)
            return upload(self, host, n, b, a)

        Forward._upload = checked
    else:
        actor_speed.inspect = meter
    return meter


def phase(slot, arm, exe, smoke):
    mode = 'submit' if smoke else 'both'
    flags = [*base.flags(mode), '--host-guard', arm]
    with tempfile.TemporaryDirectory(prefix='guard-', dir='.neural') as folder:
        root = Path(folder)
        with patch.object(base, 'flags', return_value=flags):
            result = base.phase(root, slot, mode, exe, smoke)
        for lane in result['lanes']:
            directory = root/('lane'+str(lane['slot']))
            args = json.loads((directory/'args.json').read_bytes())
            require(args['host_guard'] == arm, 'guard configuration mismatch')
            for row in lane['updates']:
                raw = (directory/('%04d.ready.json' % row['iteration'])).read_bytes()
                marker = json.loads(raw)
                require(digest(raw) == row['receipt_sha256'] and marker['identity']['args'][-2:] == flags[-2:],
                        'guard receipt mismatch')
                proof = marker['log'][-1]['ordered_host_guard']
                require(proof['guard'] == arm and proof['rows'] == row['match']['steps']
                        and not row['routes']['replayed']
                        and (smoke or proof['frames'] == sum(row['routes']['ordered_actor']['frames'])),
                        'missing guarded frames or repaired comparison')
                row['routes']['host_guard'] = proof
        return dict(result, guard=arm, library=digest(binary(smoke).read_bytes()))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path)
    args = parser.parse_args()
    smoke = args.cpu_smoke is not None
    exe = args.cpu_smoke if smoke else base.EXE
    os.environ.update(TRACE7_POLICY_THREADS='2' if smoke else '6', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', CUBLAS_WORKSPACE_CONFIG=':4096:8')
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    require(digest(exe.read_bytes()) == (base.WINDOWS if smoke else base.SIM), 'wrong simulator')
    binary(smoke)
    for arm in order(args.slot, smoke):
        print(json.dumps(phase(args.slot, arm, exe, smoke), allow_nan=False), flush=True)
