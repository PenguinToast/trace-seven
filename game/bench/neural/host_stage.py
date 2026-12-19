"""CPU staging prototype for a private copy of the E348 duplex worker.

Place this module beside the worker and use inject(original_worker_bytes)
for its experimental source. The original StreamAudit + credit boundary
and the learner's upload, update and save barriers remain mandatory.

In the unchanged E348 clock, learning.clock - learning.wait_s - collected.clock
now includes CPU preparation plus gate bookkeeping and synchronization.
Native staging_s still includes waiting. Neither is a GPU transfer timer.
"""
from hashlib import sha256
from pathlib import Path


WORKER = '627397d5f1c37f4696528f6c52d6bc8d9be77deaaa19b9590f37abff4952fdb9'
RESIDENT = 'a606fa0e47dd59c9bb86ec3665ae72feaf50f4d3ece66213976f65a2b43fc9d9'
FIELDS = ('board', 'actions', 'info', 'targets', 'states', 'rows', 'hidden', 'bpos', 'apos', 'valid')


def inject(data):
    """Change only the point at which Resident requests the learner gate."""
    data = data.replace(b'\r\n', b'\n')
    old = b"""        gate.event('learning')
        return stage(*a, **kw)
"""
    if sha256(data).hexdigest() != WORKER or data.count(old) != 1:
        raise ValueError('Expected the E348 duplex worker')
    return data.replace(old, b"""        from host_stage import prepare
        return prepare(stage, gate, *a, **kw)
""")


def prepare(stage, gate, sequences, spec, length, device, *, beliefs, pack_readout=False):
    """Construct the original CPU tables, then move them in E348 allocation order."""
    import torch

    target = torch.device(device)
    if (gate.step != 2 or target.type not in ('cpu', 'cuda') or (gate.cuda is None) != (target.type == 'cpu')
            or beliefs is not False or pack_readout is not False or spec['version'] != 2):
        raise ValueError('Expected collected dense v2 PPO without beliefs')
    source = Path(stage.__init__.__code__.co_filename).read_bytes().replace(b'\r\n', b'\n')
    if stage.__name__ != 'Resident' or sha256(source).hexdigest() != RESIDENT:
        raise ValueError('Expected the E348 Resident implementation')

    cache = stage(sequences, spec, length, 'cpu', beliefs=False)
    fields = {name for name, value in vars(cache).items() if torch.is_tensor(value)}
    if fields != set(FIELDS) or any(getattr(cache, k).device.type != 'cpu' for k in fields):
        raise ValueError('Unexpected dense Resident layout')

    # Releasing the collector is independent of acquiring learner memory.
    # Do not pin pages, create device indices, or upload anything before this.
    gate.event('learning')
    cache.device = target
    for key in FIELDS:
        value = getattr(cache, key)
        if key in ('bpos', 'apos'):
            value = torch.arange(len(value), device=target)
        else:
            value = value.to(target)
        setattr(cache, key, value)
    return cache
