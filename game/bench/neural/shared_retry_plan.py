"""E763. Reseal E721 with E633's inference-mode fix for live actor graphs.

Run from game/ with Bun on PATH. Use --check to verify the sealed successor.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
from segment_plan import members, read_plan
import shared_plan as original
from shared_plan import (ENABLED, EXE, FIELD, LABEL, LIB, LIB_SHA, PARENTS, PREFIX, REFERENCE,
                         REGISTRATIONS, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKERS, WORKLOADS,
                         adapter, job, jobs, source)


TARGET = Path('.neural/cloud-shared-e763')
PLAN = '55c3218960ee9dcf8e52c3a3cbfbcb33b56849e0704469b0d5ed504953fa9a79'
LAUNCH = '4d22df9fb4e9e39eed151cd80751bae3e662af0cbdf8c0d1e8de8f1eec9211f0'
ACTOR = PREFIX+'inference.py'
BEFORE = '1f7e92fa7db2699372b9e4250973591f4c0b1061a8f916fd991ce083652693a4'
AFTER = '3a6c702910c0a1748eb83dd803489d73ac23d9dbef9b1307540485d3d69770f9'


def overlay(folder):
    """Preserve the failed package and replace exactly one authenticated module in staging."""
    base, lanes, files = read_plan(original.TARGET)
    require(fingerprint([base, lanes, files]) == original.PLAN
            and dual_queue.plan(original.TARGET)[1] == original.LAUNCH
            and files[ACTOR] == BEFORE, 'Changed E721 inputs or workers')
    actor = Path(__file__).with_name('inference.py').read_bytes().replace(b'\r\n', b'\n')
    require(digest(actor) == AFTER, 'Expected E633 actor capture fix')
    compile(actor, ACTOR, 'exec')
    members(original.TARGET, base, files, overlay=folder, replace={ACTOR})
    with (folder/ACTOR).open('xb') as out:
        out.write(actor)
    return base, files | {ACTOR: AFTER}


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
