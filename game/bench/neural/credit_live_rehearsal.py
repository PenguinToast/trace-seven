"""E991. Rehearse each sustained pair on CPU in a disposable workspace.

From operator game/ with pinned Bun and the training Python, run
-IB bench/neural/credit_live_rehearsal.py --deals --exe PATH.
Use TRACE7_OPERATOR_GAME for a linked checkout. Read E900's signed
assignments and four E849 CPU fixtures, never external model weights.
The small CPU recipe requires direct TS attestations. Production credit
staging starts only after warmup and has separate full-size tests.
"""
import argparse
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_rehearsal import digest, read, regular, require
import circuit_rehearsal as prior
import credit_live_plan as plan
import credit_rule
import credit_window
from forecast_rehearsal import deploy, run, workers
import queue_credit_stage as worker
from relay_plan import operator_directory
from span_window import _bind
import stride_plan
import stride_rehearsal


# Rebase the synthetic counters on the signed E900 course. The original
# assignment, rate and AdamW ages remain distinct for all four lanes.
fixture = _bind(stride_rehearsal.fixture, plan=plan, source_plan=stride_plan)
pack = _bind(prior.pack, windows=credit_window)
resume = _bind(prior.resume, plan=plan, pack=pack, run=run)
compare = _bind(prior.compare, circuit_gate=worker)


def ages(target, job, course):
    """Check both initial weights, all receipts and each saved CPU optimizer."""
    import torch
    root = Path(job['outputs'][0])
    result = []
    # The lane 1 source is in .neural/study relative to this worker.
    with chdir(target):
        for slot, lane in enumerate(credit_rule.LANES):
            parent = course.parents[job['name']][lane]
            rate = credit_rule.rate(job['name'], slot)
            end = worker.prefix(course, root/lane, 4, True)
            # Inactive heads appear in the group but have no AdamW slots.
            # Match the actual synthetic parent's active set instead.
            start = credit_rule.checkpoint(root, slot)
            initial = torch.load(start, map_location='cpu', weights_only=True)['optimizer']
            path = root/lane/'0003.pt'
            row = read(path.with_suffix('.ready.json'))
            require(end >= parent['adam_steps'] + 8 and digest(path) == row['files']['.pt'],
                    'Changed terminal CPU weight or AdamW age')
            state = torch.load(path, map_location='cpu', weights_only=True)
            group, = state['optimizer']['param_groups']
            slots = state['optimizer']['state']
            require(group['lr'] == parent['rate'] == rate and state['step'] == 8
                    and state['metadata']['teacher_free'] is True and state['metadata']['games'] == 8
                    and state['metadata']['warm_rate'] == row['log'][-1]['warm_rate']
                    and group['params'] == initial['param_groups'][0]['params']
                    and slots and slots.keys() == initial['state'].keys()
                    and all(s['step'].item() == end for s in slots.values()),
                    'Wrong CPU checkpoint rate, attribution or optimizer counters')
            result.append(dict(rate=rate, steps=end-parent['adam_steps']))
    return result


def pair(root, folder, exe, slot, frozen, course, count):
    full, second = folder/'full', folder/'resumed'
    job = deploy(plan, root, full, exe, slot, frozen)
    name = job['name']
    parents = tuple(digest(full/path) for k, _, path in plan.paths() if k == name)
    require(parents == tuple(course.parents[name][lane]['checkpoint'] for lane in credit_rule.LANES),
            'Changed CPU parent pair')
    run(full, job)
    _, final = pack(full, job, 8, True, parents)
    require(deploy(plan, root, second, exe, slot, frozen) == job, 'Changed rehearsal job')
    doc = resume(full, second, job, count, parents)
    output = job['outputs'][0]
    compare(full/output, second/output, doc)
    _, after = pack(second, job, 8, True, parents)
    updates = ages(full, job, course)
    require(final['omitted'] == after['omitted'] and updates == ages(second, job, course),
            'Changed sparse commitments or optimizer path')
    print(json.dumps(dict(slot=slot, job=name, fixture=True, restored=count, omitted=len(doc['omitted']),
                          reproduced=8-count, optimizers=updates)), flush=True)


def rehearse(exe, slots, count=5, deals=False):
    require(operator_directory(HERE.parents[1], Path.cwd())
            and Path('.neural').resolve(strict=True) == Path('.neural').absolute(),
            'Run from game/ with a local research workspace')
    exe = regular(exe).resolve()
    with TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
        folder = Path(tmp)
        root = folder/plan.TARGET.name
        manifest, blobs = fixture()
        pin = credit_rule.digest(manifest)
        require(pin != credit_rule.PARENTS, 'Expected synthetic parents')
        course = credit_rule.Course(manifest, pin)
        pins = plan.assemble(root, manifest, blobs)
        require(pins['plan'] != plan.PLAN and pins['launch'] != plan.LAUNCH, 'Fixture cannot be live')
        frozen = workers(root, pins['launch'])
        if deals:
            plan.verify(root, folder/'verify', deals=True)
        print('Verified CPU inputs', json.dumps(pins), flush=True)
        for slot in slots:
            with TemporaryDirectory(dir=folder) as temp:
                pair(root, Path(temp), exe, slot, frozen, course, count)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals)
