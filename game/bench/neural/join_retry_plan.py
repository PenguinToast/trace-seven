"""Build E525 from E491 with one cold autograd CUDA context repair.

From game/ run join_retry_plan.py, then --check. Use the CPU training
Python with --cpu-smoke WINDOWS_E459 for the separate rehearsal.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from index_replicates import fingerprint
import integrated_fork
import join_plan as prior
from queue_integrated import digest, require
from segment_plan import members, read_plan


TARGET = Path('.neural/cloud-join-e525')
PREFIX = prior.PREFIX
ORIGINAL = '3736f257563b6e6da21dbd21c7fcfe07a89ff972631ce3ec3f79311f9ce637a0'
REPAIRED = '0914f7d548daf865fa17a82f530852258e75fab814bc3596a341a74a36343b4a'
PLAN = '6c9077c98a15c7dad55a620c9ca43d0a2d761ffaf0aba146cbb0453d67a3f59a'
LAUNCH = 'd26554b6b1b5f9850a77275a5ceac1dd00b0b75ff8c612e88a6d37a4354281cf'


def jobs():
    original, _ = prior.jobs()
    specs = [dict(job, name='join-525-'+suffix) for job, suffix in zip(original, ('a', 'b'), strict=True)]
    return specs, [[j['name']] for j in specs]


def inject(raw):
    # The first backward call can run on a new autograd thread. Establish
    # its current CUDA context before loading the compiled module there.
    anchor = b"    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]"
    require(digest(raw) == ORIGINAL and raw.count(anchor) == 1, 'Expected original E491 join_cast.py')
    updated = raw.replace(anchor, b'    torch.cuda.mem_get_info(device)\n' + anchor)
    require(digest(updated) == REPAIRED, 'Unexpected E525 launcher repair')
    compile(updated, 'join_cast.py', 'exec')
    return updated


def overlay(folder):
    require(prior.TARGET.resolve() == Path.cwd()/prior.TARGET, 'Expected checkout-local E491')
    config, lanes, files = read_plan(prior.TARGET)
    require(fingerprint([config, lanes, files]) == prior.PLAN
            and dual_queue.plan(prior.TARGET)[1] == prior.LAUNCH
            and (config['jobs'], lanes) == prior.jobs(), 'Changed E491 reference')
    members(prior.TARGET, config, files, overlay=folder)
    key = PREFIX+'join_cast.py'
    path = folder/key
    path.write_bytes(inject(path.read_bytes()))
    return config, files | {key: REPAIRED}


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


def smoke(exe):
    from join_results import verify
    return integrated_fork.smoke(sys.modules[__name__], exe, verify)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--check', action='store_true')
    group.add_argument('--cpu-smoke', type=Path, metavar='WINDOWS_E459')
    args = parser.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
