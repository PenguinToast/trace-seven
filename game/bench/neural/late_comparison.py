"""E833. Reuse four authenticated E449 early-switch controls with E832.

From game/ run python -IB bench/neural/late_comparison.py with CPU Torch to
rebuild the complete historical report and check each matched pair. No writes.
For packaging, iterate CONTROLS and use workload_bytes(key) unchanged with
the listed seed and --parallel 384. Use late_origins.parent_bytes(origin) for
training with fresh AdamW. control_bytes(key) is for paired evaluation only.
The two late origins have 32,768 more full-v2 games than the early origin.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import late_origins as late
from late_origins import require
import queue_window_curve as curve

ATTEMPT = late.WINDOW.parent
REPORT = '79764676064dd90ccfedd5ec898e17ea8ea3927a9619044e47d295ca35fdbc63'
ARCHIVES = {
    'window-a': late.WINDOW_SHA,
    'window-b': 'af10f16e45204fa516b2e9c4e96998ae162732f91b6d9e43829a1c7d48b3a620',
}
CONTROLS = {
    key: dict(job=job, lane=lane, seed=seed, origin=origin, workload=curve.WORKLOADS[key],
              checkpoint=checkpoint, adam_steps=steps, archive=ARCHIVES[job])
    for job, lane, seed, origin, steps, checkpoint in (
        ('window-a', 0, 619, 'horizon-e', 15390, '59fe11513eae19b77a32ece5c7a05323419ab1c2c1d9aae09e8cd0f70bd4c52c'),
        ('window-a', 1, 631, 'horizon-e', 15128, '422344e1fea57be6c505b8733812ed4b1df2ae2ac758fc9f045e07f9df45611e'),
        ('window-b', 0, 641, 'horizon-f', 15216, 'e634cc74381aa34763eb16f0d562e8eaca32d0c5147b9bd53b0130dae1e94ba3'),
        ('window-b', 1, 643, 'horizon-f', 15076, '1291a65a4356bb2ea69ca36464391ab835b348ea9d798a46484cd530ff1d0389'),
    )
    for key in (f'{job}-{lane}',)
}


def _read(key, field, suffix):
    pin = CONTROLS[key]
    job = pin['job']
    path = ATTEMPT/(job+'.tar.gz')
    member = f".neural/{job}/lane{pin['lane']}{suffix}"
    return late.member(path, pin['archive'], member, pin[field])


def workload_bytes(key):
    """Keep the exact 40 registration lists and original per-round chance labels."""
    return _read(key, 'workload', '-workload.json')


def control_bytes(key):
    """Return the recorded update 40 checkpoint, including its historical optimizer."""
    return _read(key, 'checkpoint', '/0039.pt')


def check_lane(device, key):
    pin = CONTROLS[key]
    lane = 'lane'+str(pin['lane'])
    run = device['training'][lane]
    require(key == f"{device['job']}-{pin['lane']}" and device['job'] == pin['job']
            and device['archive'] == pin['archive'] and device['initial'] == late.warm_rate.TRANSFER
            and device['seeds'][pin['lane']] == pin['seed']
            and device['endpoints'][lane] == device['window']['measured'][lane+'/0039.pt'] == pin['checkpoint']
            and device['coverage'][lane]['backward'] == pin['adam_steps']
            and (run['updates'], run['epochs'], run['games']) == (40, 2, 17280),
            'Wrong control, age or workload for '+key)


def check_pair(key, parent, control):
    pin = CONTROLS[key]
    profile = late.PROFILE
    origin = late.PARENTS[pin['origin']]
    require(parent['metadata'] == dict(teacher_free=True, transfer_from=origin['source'], profile=profile)
            and parent['step'] == origin['step'] and 'optimizer' not in parent
            and parent['schema']['profile'] == profile
            and all(parent[k] == control[k] for k in ('schema', 'catalog_hash', 'config')),
            'Incorrect delayed origin or compact inputs for '+key)
    meta = dict(teacher_free=True, games=17280, profile=profile, source=f".neural/{pin['job']}/scratch.pt",
                ppo_no_prefill=True, catalogue_padding=True)
    slots = control['optimizer']['state']
    require(control['metadata'] == meta and control['step'] == 80 and len(slots) == 100
            and all(s['step'].item() == pin['adam_steps'] for s in slots.values()),
            'Wrong control metadata or optimizer for '+key)


def report():
    import model
    import torch
    import window_results
    saved = late.regular(ATTEMPT.parent/'window.verified.json').read_bytes()
    require(sha256(saved).hexdigest() == REPORT, 'Wrong E449 report')
    # The original reader authenticates both archives, all 160 schedules and
    # PPO receipts, including deal seeds, exact workload hashes and all panels.
    data = window_results.report(ATTEMPT)
    require(json.loads(json.dumps(data, allow_nan=False)) == json.loads(saved), 'E449 reproduction failed')
    pairs = {}
    for device, origin in zip(data['devices'], late.PARENTS, strict=True):
        raw = late.parent_bytes(origin)
        parent = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
        for i in range(2):
            key = f"{device['job']}-{i}"
            check_lane(device, key)
            _, control = model.load(BytesIO(control_bytes(key)), parent['schema'], 'cpu')
            check_pair(key, parent, control)
            require(all(torch.isfinite(t).all() for t in control['model'].values()), 'Nonfinite control')
            pairs[key] = dict(CONTROLS[key], parent=sha256(raw).hexdigest(), initial=device['initial'],
                              step=control['step'], deal_pattern=key+'/{i}/0', updates=40, games=17280)
    require(pairs.keys() == CONTROLS.keys() == curve.WORKLOADS.keys(), 'Incomplete E449 control set')
    return pairs


if __name__ == '__main__':
    import torch
    torch.set_num_threads(1)
    print(json.dumps(report(), sort_keys=True))
