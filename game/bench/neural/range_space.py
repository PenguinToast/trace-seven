"""Reclaim verified lane copies from the two completed speed benchmarks before E712.

Keep both delta bases, results, checkpoint archives and monitors. The original
operator owns this handoff. Do not touch any directory chosen by the worker.
"""
import json
import os

import encoder_graph_plan as encoder
import range_plan
import retire_sequence
import stream_follow as follow
from stream_follow import check, d
import union_plan as union


def closed(folder, key, after, receipt, instance, devices):
    check(folder.parent == range_plan.TARGET.resolve() and key == range_plan.LAUNCH
          and after.parent == encoder.TARGET.resolve() and after == after.resolve(strict=True),
          'Unexpected training or benchmark folder')
    items = []
    for study, label in ((encoder, 'encoder'), (union, 'union')):
        selected = json.loads(retire_sequence._file(folder/'selection.json'))['after']
        past = study.TARGET.resolve(strict=True)/selected['attempt']
        check(past.parent == study.TARGET.resolve() and past.resolve(strict=True) == past
              and (items or past == after) and selected['plan'] == study.LAUNCH
              and selected == follow.predecessor(folder, receipt, instance, past)
              and not os.path.lexists(past/'sequence.json'), 'Unexpected benchmark predecessor')
        record = json.loads(retire_sequence._file(past/(label+'.verified.json')))
        check(record['pins']['launch'] == study.LAUNCH and len(record['devices']) == 2
              and set(record['archives']) == {job['name'] for job in study.jobs()[0]}
              and json.loads(retire_sequence._file(past/'deployed.json')) ==
              dict(key=study.LAUNCH, devices=devices, attempt=past.name), 'Incomplete benchmark evidence')
        items.append((past, study.LAUNCH))
        folder = past
    return items


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    entries = closed(folder, key, after, receipt, lease['id'], devices)
    budget.reserve(1_048_576)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    for past, launch in entries:
        store = d.archives(past.parent.name, secret)['scratch']

        def verify():
            guard()
            check(d.v.watching(receipt) and d.devices(ssh, lease['gpu']) == devices
                  and not any(os.path.lexists(folder/k) for k in ('staging.json', 'deployed.json')),
                  'Changed GPU or staging during recovery')

        def run(preview=None):
            return retire_sequence.closed_inputs(ssh, past, launch, store, seed=False,
                                                  guard=verify, preview=preview)
        preview = run()
        check(set(preview['slots']) == {'0', '1'} and preview['seed'] is False
              and 0 <= preview['total_bytes'] <= 500_000_000, 'Unexpected lane inputs')
        if not preview['total_bytes']:
            continue
        # closed_inputs requires a fresh equality check, verifies each R2
        # receipt and local terminal hash, then requires an empty readback.
        with (folder/(past.parent.name+'.inputs.preview.json')).open('x') as out:
            json.dump(preview, out)
        check(entries == closed(folder, key, after, receipt, lease['id'], devices),
              'Benchmark identity changed during preview')
        done = run(preview)
        with (folder/(past.parent.name+'.inputs.done.json')).open('x') as out:
            json.dump(done, out)
        print('Retired verified benchmark inputs', past.parent.name, done['total_bytes'], flush=True)
