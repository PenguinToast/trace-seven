"""Stage E859's CPU scorer from E851 without opening any development deals.

From game/ with CUDA disabled run python -IB bench/neural/relay_reference.py
--stage once. Omit --stage to authenticate the existing scorer and Past.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest, require
import completed_overlay
from index_replicates import fingerprint
from queue_relay import STAGING
import relay_plan as plan
from segment_plan import control_reference, members, read_plan


FIELD = Path('.neural/relay-field-e859')
SOURCE = plan.FROZEN.rstrip('/')
FROZEN = FIELD/SOURCE
WINDOWS = 'c86ef3b305af00926cc26d3e348f7c49ea462594dfbda569af3393f2c782971b'
ARENA = plan.PREFIX+'arena.py'


def _verify(folder, expected):
    frozen = folder/SOURCE
    require(folder.resolve(strict=True) == folder.absolute()
            and {p.relative_to(folder).as_posix(): digest(p) for p in frozen.rglob('*') if p.is_file()}
                == expected
            and digest(folder/plan.PAST) == plan.PAST_SHA, 'Changed E859 scorer or Past')
    require(control_reference(frozen, 'controls.py') == plan.REFERENCE, 'Changed E859 Linux controls')
    # The scorer uses native pathlib sorting. A Windows cache has a different
    # key even when every control dependency matches the Linux worker.
    probe = ("import sys;sys.path.insert(0,'bench/neural');import torch,controls,panel,arena;"
             "assert not torch.cuda.is_available();print(controls.reference_hash())")
    native = subprocess.check_output([sys.executable, '-IB', '-c', probe], cwd=frozen, text=True).strip()
    require(native == (WINDOWS if os.name == 'nt' else plan.REFERENCE), 'Changed E859 native controls')
    return native


def reference(stage=False):
    jobs, lanes, files = read_plan(plan.source.TARGET)
    require(fingerprint([jobs, lanes, files]) == plan.source.PLAN and files[plan.PAST] == plan.PAST_SHA,
            'Changed E851 evaluator inputs')
    source = {k: v for k, v in files.items() if k.startswith(plan.FROZEN)}
    expected = source | {ARENA: STAGING['arena.py']} | {plan.FROZEN+k: v for k, v in plan.SOURCES.items()}
    if not stage:
        return _verify(FIELD, expected)
    require(not os.path.lexists(FIELD) and FIELD.resolve() == FIELD.absolute(), 'Unexpected E859 field')
    with TemporaryDirectory(dir=FIELD.parent.resolve()) as tmp:
        dest = Path(tmp)/FIELD.name
        members(plan.source.TARGET, jobs, files, overlay=dest, replace=set(files)-set(source)-{plan.PAST})
        # Only arena.py affects CPU scoring. Leave Linux training libraries
        # and all learner weights out of this private evaluation tree.
        hooks = completed_overlay.inject((dest/ARENA).read_bytes(),
                                         (dest/(plan.PREFIX+'stream_epoch.py')).read_bytes())
        (dest/ARENA).write_bytes(hooks[ARENA])
        plan.evidence(dest, source)
        key = _verify(dest, expected)
        dest.rename(FIELD)
    return key


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--stage', action='store_true')
    print(reference(cli.parse_args().stage))
