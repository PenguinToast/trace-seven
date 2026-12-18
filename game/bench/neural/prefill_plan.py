"""Package E248 or E289 offline from the pinned E199b actor base. Run from game/ with -B.

The E245 paired harness is adapted only inside this disposable payload. Its
measurement, update, epoch, checkpoint and input comparisons are unchanged.
Use --combined for E289 and --check to verify an existing package.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_pair_report import (ACTOR_LAUNCH, ACTOR_PLAN, COMBINED_LAUNCH, COMBINED_ORDERS, COMBINED_PLAN,
                              PREFILL_LAUNCH, PREFILL_ORDERS, PREFILL_PLAN, registrations)
from index_replicates import fingerprint
from segment_plan import SOURCE, members, read_plan, windows_json


TARGET = Path('.neural/cloud-prefill-e248')
COMBINED = Path('.neural/cloud-combined-e289')
PREFIX = '.neural/actor-a-source/bench/neural/'


def source(name, pin=None):
    path = HERE / name
    if path.resolve(strict=True) != path or not path.is_file():
        raise ValueError('Expected regular benchmark script')
    data = path.read_bytes().replace(b'\r\n', b'\n')
    if pin is not None:
        data = data.replace(b'\n', b'\r\n')
        if sha256(data).hexdigest() != pin:
            raise ValueError('Changed E245 harness ' + name)
    return data


def scripts(*, combined=False):
    harness = source('submission_bench.py', '84eda403395f1050b7cf14082a6419a80f26054e94ff1d32c6fb04b9778a6b92')
    # Pin the entire source before renaming the comparison, labels and worker.
    # In particular the exact=True paired path still compares every checkpoint.
    meter = source('actor_meter.py', '3bf3544b0e2c029888bdfd5e7adfa893a61ca78d0f899a7057250d60e8844aee')
    result = {PREFIX + 'actor_meter.py': meter, PREFIX + 'prefill_bench.py': source('prefill_bench.py')}
    if combined:
        # Keep the original standalone --pair choices untouched. Both E289
        # arms disable fill during PPO, only the treatment segments the lookup.
        harness = (harness.replace(b"'padding-first', 'segment-first'", b"'no-prefill-first', 'segment-first'")
                   .replace(b"segment_order == 'padding-first'", b"segment_order == 'no-prefill-first'")
                   .replace(b"if treated else 'padding'", b"if treated else 'no-prefill'")
                   .replace(b'padding_over_segment', b'no_prefill_over_combined')
                   .replace(b'segmented catalogue gradients', b'catalogue reductions with PPO prefill off')
                   .replace(b'segment', b'combined'))
        for name in ('combined_bench.py', 'segment_bench.py', 'catalogue_backward.py'):
            result[PREFIX + name] = source(name)
    else:
        harness = (harness.replace(b'segment-first', b'no-prefill-first')
                   .replace(b"'segment'", b"'no-prefill'")
                   .replace(b'padding_over_segment', b'padding_over_no_prefill')
                   .replace(b'segmented catalogue gradients', b'PPO allocation prefill')
                   .replace(b'segment', b'prefill'))
    result[PREFIX + 'submission_bench.py'] = harness
    return result


def jobs(base, *, combined=False):
    pair = []
    prefix, orders = ('combined', COMBINED_ORDERS) if combined else ('prefill', PREFILL_ORDERS)
    for job, order in zip(base['jobs'], orders, strict=True):
        name = job['name'].replace('actor-', prefix+'-', 1)
        args = job['args'].copy()
        args[2] = '.neural/' + name
        i = args.index('--actor-order')
        args[i:i+2] = [f'--{prefix}-order', order]
        pair.append(dict(name=name, args=args, outputs=[args[2]]))
    return pair, [[job['name']] for job in pair]


def verify(root, base, manifest, additions, *, combined=False):
    plan, lanes, files = read_plan(root)
    pair, groups = jobs(base, combined=combined)
    if (plan != dict(base, inputs=plan['inputs'], jobs=pair) or lanes != groups
            or files != manifest | {k: sha256(v).hexdigest() for k, v in additions.items()}
            or (root / 'jobs.json').read_bytes() != windows_json(plan)
            or (root / 'lanes.json').read_bytes() != windows_json(groups)):
        raise ValueError('Unexpected prefill package')
    members(root, plan, files)
    pins, rounds = registrations(root, plan, pair[0]['args'])
    signature, launch = fingerprint([plan, lanes, files]), dual_queue.plan(root)[1]
    expected = (COMBINED_PLAN, COMBINED_LAUNCH) if combined else (PREFILL_PLAN, PREFILL_LAUNCH)
    if (signature, launch) != expected:
        raise ValueError('Changed frozen prefill package or launch payload')
    return dict(plan=signature, launch=launch, inputs=plan['inputs'],
                files=len(files), bytes=(root / 'inputs.tar.gz').stat().st_size,
                pins=pins, games=sum(r['games'] for r in rounds))


def build(check=False, *, combined=False):
    target = COMBINED if combined else TARGET
    if Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE:
        raise ValueError('Run from game/ using the original local source directory')
    base, lanes, manifest = read_plan(SOURCE)
    if fingerprint([base, lanes, manifest]) != ACTOR_PLAN or dual_queue.plan(SOURCE)[1] != ACTOR_LAUNCH:
        raise ValueError('Expected the pinned E199b plan and launcher')
    additions = scripts(combined=combined)
    if check:
        members(SOURCE, base, manifest)
        return verify(target, base, manifest, additions, combined=combined)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp) / target.name
        overlay = root / 'overlay'
        members(SOURCE, base, manifest, overlay=overlay, replace=additions)
        for name, data in additions.items():
            with (overlay / name).open('xb') as out:
                out.write(data)
        pair, groups = jobs(base, combined=combined)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair],
                          manifest.keys() | additions.keys(), overlay / 'bun')
        (root / 'lanes.json').write_bytes(windows_json(groups))
        (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = verify(root, base, manifest, additions, combined=combined)
        overlay.rename(Path(tmp) / 'assembled')
        root.rename(target)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--combined', action='store_true', help='E289 compares no-prefill with and without segmentation')
    args = parser.parse_args()
    print(json.dumps(build(args.check, combined=args.combined), indent=2))
