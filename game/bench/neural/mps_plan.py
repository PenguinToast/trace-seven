"""E520. Build the private MPS comparison over E470, then repeat with --check.

Use --cpu-smoke WINDOWS_E459 for a two-pair dry run without a CUDA server.
"""
import argparse
import json
from pathlib import Path
import sys
from textwrap import indent

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from index_replicates import fingerprint
import integrated_fork
import integrated_plan as base
from queue_integrated import digest, require
from segment_plan import members, read_plan


TARGET = Path('.neural/cloud-mps-e520')
PREFIX = base.PREFIX
DUPLEX = '627397d5f1c37f4696528f6c52d6bc8d9be77deaaa19b9590f37abff4952fdb9'
PLAN = '1961d0106b88ae38bccacd1eb9b5970c714b4a1fe621db780d2df6083bbe11e2'
LAUNCH = '1c4034eba3d1a2b6745d82bf2b7cb825a0b8c8dcf79c714c1b4bc2efffba899d'


def jobs():
    specs = [dict(name='mps-520-'+suffix, args=[PREFIX+'queue_mps.py', '--slot', str(i)],
                  outputs=[]) for i, suffix in enumerate(('a', 'b'))]
    return specs, [[j['name']] for j in specs]


def inject(raw):
    """Install the same admission barrier in both arms. Preserve every E470 training call."""
    require(digest(raw) == DUPLEX, 'wrong E470 duplex worker')
    source = raw.decode()
    cleanup = source[source.index('            for proc in procs:\n'):source.index('        for slot, data in enumerate(runs):')]
    require('os.killpg' in cleanup and 'proc.wait()' in cleanup, 'missing original cleanup')
    edits = (
        ("    gate = _Gate(folder, slot,", """        from mps_session import child_ready
        child_ready(folder, slot, info['deadline'])
    gate = _Gate(folder, slot,"""),
        ('*, smoke=False, timeout=1500, serial=False):',
         '*, smoke=False, timeout=1500, serial=False, session=None):'),
        ('    env = os.environ.copy()', """    _require(not serial and (session is None) == smoke, 'wrong session mode')
    env = os.environ.copy()
    if session is not None:
        env = session.environment(env)"""),
        ('            wait()\n            end, unix_end', """            if session is not None:
                session.admit(procs, folder, info['deadline'])
            wait()
            end, unix_end"""),
        (cleanup, """            if session is not None:
                session.reap(procs)
            else:
"""+indent(cleanup, '    ')),
    )
    for old, new in edits:
        require(source.count(old) == 1, 'changed duplex hook')
        source = source.replace(old, new)
    compile(source, 'duplex_worker.py', 'exec')
    return source.encode()


def overlay(folder):
    original, groups, files = read_plan(base.TARGET)
    require(fingerprint([original, groups, files]) == base.PLAN and dual_queue.plan(base.TARGET)[1] == base.LAUNCH,
            'unverified E470 package')
    members(base.TARGET, original, files, overlay=folder)
    expected = files.copy()
    key = PREFIX+'duplex_worker.py'
    data = inject(base.read(folder/key))
    (folder/key).write_bytes(data)
    expected[key] = digest(data)
    for name in ('mps_session.py', 'queue_mps.py'):
        body = base.read(HERE/name).replace(b'\r\n', b'\n')
        compile(body, name, 'exec')
        with (folder/PREFIX/name).open('xb') as out:
            out.write(body)
        expected[PREFIX+name] = digest(body)
    return original, expected


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


def smoke(exe):
    from mps_results import verify
    return integrated_fork.smoke(sys.modules[__name__], exe, verify)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--check', action='store_true')
    group.add_argument('--cpu-smoke', type=Path, metavar='WINDOWS_E459')
    args = parser.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
