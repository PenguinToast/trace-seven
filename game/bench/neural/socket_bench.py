"""E331. Vary only the Rust primary's stdout inside the E310 fast-referee arm.

The worker runs on Linux. Receipt validation is portable and needs no Torch.
"""
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_meter import COUNTS
import referee_bench


MODES = ('no-prefill', 'socket')
SNDBUF = 1 << 20


def _socket_process(command):
    if sys.platform != 'linux':
        raise ValueError('The anonymous socket benchmark requires Linux')
    receiver, sender = socket.socketpair()
    with receiver, sender:
        sender.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, SNDBUF)
        effective = sender.getsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF)
        reader = receiver.makefile('rb')
        try:
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=sender)
        except BaseException:
            reader.close()
            raise
        # Drop both parent socket handles before the driver can read. The
        # makefile keeps just the read endpoint alive until Popen.__exit__.
        process.stdout = reader
    return process, effective


class Transport:
    """Proxy for native's module binding, never subprocess.Popen globally."""
    def __init__(self, mode, args):
        if mode not in MODES or type(args.iterations) is not int or args.iterations < 1:
            raise ValueError('Expected a paired transport mode with complete rounds')
        self.mode, self.args = mode, args
        self.starts = 0

    def __getattr__(self, name):
        return getattr(subprocess, name)

    def Popen(self, cmd, *pos, **kw):
        if not isinstance(cmd, (tuple, list)) or len(cmd) < 2 or cmd[1] != 'shadow-policy':
            return subprocess.Popen(cmd, *pos, **kw)
        expected = [self.args.exe, 'shadow-policy', self.args.output / f'{self.starts:04d}.json']
        if (self.starts >= self.args.iterations or list(cmd) != expected or pos
                or kw != dict(stdin=subprocess.PIPE, stdout=subprocess.PIPE)):
            raise ValueError('Unexpected primary simulator launch')
        if self.mode == 'socket':
            process, effective = _socket_process(cmd)
            requested = SNDBUF
        else:
            process = subprocess.Popen(cmd, **kw)
            requested = effective = 0
        try:
            print(json.dumps(dict(shadow_transport=self.mode, round=self.starts,
                                  requested=requested, effective=effective)), flush=True)
        except BaseException:
            # No owner has entered the process context yet. It could already
            # be blocked writing a large frame to an unread socket or pipe.
            with process:
                process.kill()
            raise
        self.starts += 1
        return process


def run(mode, args):
    import native
    transport = Transport(mode, args)
    with patch.object(native, 'subprocess', transport):
        result = referee_bench.run('referee', args)
    if transport.starts != args.iterations:
        raise RuntimeError('Missing primary simulator launches')
    return result


def _settings(mode, requested, effective):
    # Linux reports the effective limit including kernel overhead, and may
    # clamp the request according to host policy. Do not assume it doubled.
    return (type(requested) is int and type(effective) is int and
            (requested == SNDBUF and 0 < effective <= 2*SNDBUF if mode == 'socket'
             else requested == effective == 0))


def evidence(rows, mode, rounds, cuda):
    proof = referee_bench.evidence(rows, 'referee', rounds, cuda)
    if (mode not in MODES or proof['referee_calls'] != rounds
            or not re.fullmatch('[0-9a-f]{64}', proof['referee_sha256'])):
        raise ValueError('Expected the same fast referee for every primary launch')
    effective = []
    for i, row in enumerate(rows):
        if 'shadow_transport' not in row:
            continue
        if (set(row) != {'shadow_transport', 'round', 'requested', 'effective'}
                or row['shadow_transport'] != mode or type(row['round']) is not int
                or row['round'] != len(effective)
                or not _settings(mode, row['requested'], row['effective'])
                or i < 1 or i+2 >= len(rows) or 'referee' not in rows[i-1]
                or 'arena' not in rows[i+1] or 'actor' not in rows[i+2]):
            raise ValueError('Invalid or misplaced primary transport evidence')
        effective.append(row['effective'])
    if len(effective) != rounds:
        raise ValueError('Incomplete primary transport coverage')
    return dict(proof, mode=mode, socket_stdout=mode == 'socket',
                socket_sndbuf=SNDBUF if mode == 'socket' else 0,
                socket_effective=effective, shadow_starts=len(effective))


def compare(first, second):
    if {first['mode'], second['mode']} != set(MODES):
        raise ValueError('Expected pipe and socket arms')

    def signature(run):
        actor, n = run['actor'], run['shadow_starts']
        if (type(n) is not int or n < 1 or n != run['referee_calls']
                or n != len(actor['dispatch']) or actor['mode'] != 'stock'
                or run['socket_stdout'] is not (run['mode'] == 'socket')
                or len(run['socket_effective']) != n
                or not all(_settings(run['mode'], run['socket_sndbuf'], size)
                           for size in run['socket_effective'])):
            raise ValueError('Unverified transport or actor settings')
        return (run['referee_sha256'], n, actor['dispatch'], run['graph_activity'],
                run['reused_rounds'],
                {k: tuple(v[name] for name in COUNTS) for k, v in actor['bands'].items()})

    if signature(first) != signature(second):
        raise ValueError('Changed referee, actor, graph or credit during transport comparison')


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    run(sys.argv[1], native.arguments(sys.argv[2:]))
