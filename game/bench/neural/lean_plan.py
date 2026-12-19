"""Assemble E532. Run from game/, then --check or --cpu-smoke WINDOWS_E459."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from index_replicates import fingerprint
import integrated_fork
import integrated_plan as base
import lean_actor
from queue_integrated import digest, require
from segment_plan import members, read_plan


TARGET = Path('.neural/cloud-lean-e532')
PREFIX = base.PREFIX
PLAN = 'c0c659cbbf0b44cc5875d6341fe7bb9e0ef2b99c25719c98d74e63f175b13f69'
LAUNCH = '54011045abfa279340123dbf2be6a4628042ab48820d75a9520c4fb722937003'


def jobs():
    specs = [dict(name='lean-532-'+suffix, args=[PREFIX+'queue_lean.py', '--slot', str(i)],
                  outputs=[]) for i, suffix in enumerate(('a', 'b'))]
    return specs, [[job['name']] for job in specs]


def overlay(folder):
    original, groups, files = read_plan(base.TARGET)
    require(fingerprint([original, groups, files]) == base.PLAN
            and dual_queue.plan(base.TARGET)[1] == base.LAUNCH, 'unverified E470 package')
    members(base.TARGET, original, files, overlay=folder)
    key = PREFIX+'native.py'
    data = lean_actor.inject('native.py', base.read(folder/key))
    (folder/key).write_bytes(data)
    expected = dict(files)
    expected[key] = digest(data)
    for name in ('lean_actor.py', 'queue_lean.py'):
        source = base.read(HERE/name).replace(b'\r\n', b'\n')
        compile(source, name, 'exec')
        with (folder/(PREFIX+name)).open('xb') as dst:
            dst.write(source)
        expected[PREFIX+name] = digest(source)
    return original, expected


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    g = p.add_mutually_exclusive_group()
    g.add_argument('--check', action='store_true')
    g.add_argument('--cpu-smoke', type=Path, metavar='WINDOWS_E459')
    args = p.parse_args()
    if args.cpu_smoke:
        from lean_results import verify
        result = integrated_fork.smoke(sys.modules[__name__], args.cpu_smoke, verify)
    else:
        result = build(args.check)
    print(json.dumps(result, allow_nan=False))
