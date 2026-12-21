"""Exercise full joint publication and recovery on two tiny E769 updates.

Run from game/ with CUDA hidden, the E627 encoder and Bun on PATH.
"""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import specialist_trial as trial
from specialist_trial import native, digest, require


def equal(x, y):
    require(type(x) is type(y), 'Changed saved type')
    if isinstance(x, dict):
        require(x.keys() == y.keys(), 'Changed keys')
        for key in x:
            equal(x[key], y[key])
    elif isinstance(x, (tuple, list)):
        for a, b in zip(x, y, strict=True):
            equal(a, b)
    elif torch.is_tensor(x):
        require(x.dtype == y.dtype and torch.equal(x, y), 'Changed tensor')
    else:
        require(x == y, 'Changed saved scalar')


def check(root):
    import e769_inputs as source
    arm = 'a'
    raw = (source.ROOT/'a.json').read_bytes()
    require(not torch.cuda.is_available() and trial.sha256(raw).hexdigest() == source.PINS[arm],
            'Expected CPU-only E769 probe')
    rounds = json.loads(raw)['rounds'][:2]
    for r in rounds:
        r.update(games=2, parallel=2, pairs=r['pairs'][:2])
    path = root/'small.json'
    path.write_text(json.dumps(dict(rounds=rounds)))

    def configure(name):
        job = trial.arguments(arm, root/name)
        job.device = 'cpu'
        job.bf16 = job.cuda_graphs = job.compact_graphs = job.pinned_readback = False
        job.parallel = job.iterations = job.audit_workers = 2
        job.workload = path
        return job

    with patch.multiple(trial, COUNT=2, GAMES=2), patch.dict(source.PINS, a=digest(path)):
        args = configure('initial')
        native.run(args, specialists=trial.Specialists(arm))
        first = args.output/'0000.pair.json'
        jobs, row = trial.restart(configure('restart'), args.output, 0, digest(first))
        native.run(jobs['corp'], specialists=trial.Specialists(arm, (jobs, row)))
        folders = [args.output, jobs['corp'].output]
        a, b = [json.loads((folder/'0001.pair.json').read_bytes()) for folder in folders]
        for key in ('proof', 'parents'):
            equal(a[key], b[key])
        for side in trial.SEATS:
            files = [trial.checkpoint(folder, side, 1) for folder in folders]
            for file, receipt in zip(files, (a, b), strict=True):
                require(digest(file) == receipt['checkpoints'][side], 'Unpublished seat')
            equal(*(torch.load(file, weights_only=True, map_location='cpu') for file in files))
        print('Both specialist states match after paired recovery.')


if __name__ == '__main__':
    with TemporaryDirectory(dir='.neural') as temp:
        check(Path(temp))
