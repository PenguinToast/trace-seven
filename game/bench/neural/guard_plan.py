"""Build the E498 ordered actor guard comparison from the intact E470 package.

Run guard_plan.py from game/, then --check. With Torch and Bun use
--cpu-smoke WINDOWS_E459 to execute and validate both archived jobs.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import integrated_fork
import dual_queue
from index_replicates import fingerprint
import integrated_plan as base
import queue_guard as trial
from queue_integrated import digest, require
from segment_plan import members, read_plan


TARGET = Path('.neural/cloud-guard-e498')
PREFIX = base.PREFIX
NATIVE = '123b315ceaf11bf0bd807307f979503318b2f479ebc109be944bf2f5bcd92f14'
LIBRARY = Path('.neural/guard-e497')
PLAN = '15260f330d2179b0952ed86a72637474c0150e650384bdc79db968fa0845947e'
LAUNCH = 'e0e95eb73529667c0c297fa48d1e54b67788f59e2cf1e647fa101306e7d98aee'


def jobs():
    specs = [dict(name='guard-498-'+suffix, args=[PREFIX+'queue_guard.py', '--slot', str(i)],
                  outputs=[]) for i, suffix in enumerate(('a', 'b'))]
    return specs, [[j['name']] for j in specs]


def inject(raw):
    """Measure both implementations using the exact E470 observations."""
    require(digest(raw) == NATIVE, 'expected E470 native worker')
    edits = (
        ("    p.add_argument('--ordered-actor',",
         """    p.add_argument('--host-guard', required=True, choices=('python', 'rust'))
    p.add_argument('--ordered-actor',"""),
        ('        actor = attach(graphs, args, teacher_free)',
         """        actor = attach(graphs, args, teacher_free)
    from queue_guard import install
    host_guard = install(args, actor)"""),
        ('ordered_ppo=coverage, total_s=total,', 'ordered_ppo=coverage, ordered_host_guard=host_guard.finish(), total_s=total,'),
    )
    source = raw.decode()
    for before, after in edits:
        require(source.count(before) == 1, 'changed native hook')
        source = source.replace(before, after)
    compile(source, 'native.py', 'exec')
    return source.encode()


def overlay(folder):
    original, groups, files = read_plan(base.TARGET)
    require(fingerprint([original, groups, files]) == base.PLAN
            and dual_queue.plan(base.TARGET)[1] == base.LAUNCH, 'unverified E470 package')
    members(base.TARGET, original, files, overlay=folder)
    extra = {}
    for name in ('actor_guard.py', 'queue_guard.py'):
        body = base.read(HERE/name).replace(b'\r\n', b'\n')
        compile(body, name, 'exec')
        extra[PREFIX+name] = body
    library = base.read(LIBRARY/'libactor_guard.so')
    require(library.startswith(b'\x7fELF') and digest(library) == trial.LINUX, 'wrong native guard')
    extra['.neural/libactor_guard.so'] = library
    require(files.keys().isdisjoint(extra), 'unexpected override')
    expected = dict(files)
    key = PREFIX+'native.py'
    data = inject(base.read(folder/key))
    (folder/key).write_bytes(data)
    expected[key] = digest(data)
    for name, data in extra.items():
        with (folder/name).open('xb') as out:
            out.write(data)
        expected[name] = digest(data)
    return original, expected


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


def smoke(exe):
    from guard_results import check_report

    def prepare(root):
        library = base.read(LIBRARY/'actor_guard.dll')
        require(digest(library) == trial.WINDOWS, 'wrong pilot library')
        with (root/'.neural/actor_guard.dll').open('xb') as out:
            out.write(library)

    return integrated_fork.smoke(sys.modules[__name__], exe, check_report, prepare)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--check', action='store_true')
    group.add_argument('--cpu-smoke', type=Path, metavar='WINDOWS_E459')
    args = parser.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
