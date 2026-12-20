"""E610. Compare two fitted last-layer steps against their frozen E570 parents.

From game/ run step_panel.py BASE OUT --fit A.npz B.npz --fit-sha256 A_SHA B_SHA
with --stage before the E570 development panels. Replace --stage with
--stage-sha256 STAGE_SHA to verify the checkpoints, receipts and results.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import model
import query_panel


WEIGHT = 'policy.3.weight'
BUDGET = .12


def fit(raw, digest, arm, parent):
    require(sha256(raw).hexdigest() == digest, 'Changed step file')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        fields = ('arm', 'parent', 'budget', 'delta')
        require(all(data.files.count(k) == 1 for k in fields), 'Missing or duplicate step field')
        label, source, budget, delta = (data[k] for k in fields)
        require(label.shape == source.shape == budget.shape == ()
                and label.item() == arm and source.item() == parent
                and budget.dtype.kind == 'f' and budget.item() == BUDGET, 'Wrong step ancestry or budget')
        require(delta.dtype == np.float64 and delta.shape == (2, 192)
                and np.isfinite(delta).all(), 'Expected one finite FP64 row per seat')
    return torch.from_numpy(delta)


def expected(base, arm, path, digest):
    raw = (base/(arm+'.pt')).read_bytes()
    parent = query_panel.PARENTS['span-'+arm]['checkpoint']
    require(sha256(raw).hexdigest() == parent, 'Changed E475 parent')
    step = fit(path.read_bytes(), digest, arm, parent)
    data = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    weight = data['model'][WEIGHT]
    require(data['metadata']['teacher_free'] is True and data['schema']['profile'] == 'manual-compact-9-pass'
            and data['config'] == dict(width=192, depth=3, mechanics=True)
            and weight.shape == step.shape and weight.dtype == torch.float32, 'Unexpected Scratch policy')
    # One unscaled add per seat. Apply temperature only in the evaluator.
    updated = (weight.double() + step).to(weight.dtype)
    require(torch.isfinite(updated).all() and (updated != weight).any(), 'Invalid or empty policy step')
    data['model'][WEIGHT] = updated
    data.pop('optimizer')
    data['metadata']['policy_step'] = dict(arm=arm, source=parent, fit=digest, budget=BUDGET,
                                          parameter=WEIGHT, evaluation_only=True)
    return data


def verify(blob, target):
    """Check the stored tensors, including dtype, before model.load can cast them."""
    net, actual = model.load(BytesIO(blob), target['schema'], 'cpu')
    require(net.routes is None and isinstance(net.policy[-1], torch.nn.Linear)
            and dict(net.named_parameters())[WEIGHT] is net.policy[-1].weight,
            'Expected the ordinary final linear policy')
    tensors = actual.pop('model')
    require(actual == {k: v for k, v in target.items() if k != 'model'}
            and tensors.keys() == target['model'].keys()
            and all(tensors[k].dtype == v.dtype and torch.equal(tensors[k], v)
                    for k, v in target['model'].items()), 'Unexpected checkpoint changes')


def checkpoints(base, folder, files, pins, stage_sha=None):
    query_panel.check_base(base)
    if stage_sha is None:
        require(not folder.exists(), 'Choose a fresh output directory')
    else:
        raw = (folder/'stage.json').read_bytes()
        require(sha256(raw).hexdigest() == stage_sha, 'Changed stage receipt')
        receipt = json.loads(raw)
        require(receipt.keys() == {'a', 'b'}, 'Incomplete stage')

    rows, blobs = {}, {}
    for arm, path, digest in zip('ab', files, pins, strict=True):
        target = expected(base, arm, path, digest)
        if stage_sha is None:
            stream = BytesIO()
            torch.save(target, stream)
            blob = stream.getvalue()
        else:
            # Different Torch releases can serialize identical tensors differently.
            # Bind the exact bytes used by the evaluator, then reconstruct the fit.
            blob = (folder/(arm+'.pt')).read_bytes()
        rows[arm] = dict(**target['metadata']['policy_step'], checkpoint=sha256(blob).hexdigest())
        if stage_sha is not None:
            require(rows[arm] == receipt[arm], 'Changed fitted checkpoint or ancestry')
        verify(blob, target)
        blobs[arm] = blob

    if stage_sha is None:
        folder.mkdir()
        for arm, blob in blobs.items():
            with (folder/(arm+'.pt')).open('xb') as out:
                out.write(blob)
        raw = json.dumps(rows, sort_keys=True, indent=2, allow_nan=False).encode()
        with (folder/'stage.json').open('xb') as out:
            out.write(raw)
    return dict(stage=sha256(raw).hexdigest(),
                checkpoints={k: v['checkpoint'] for k, v in rows.items()}), blobs


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--fit', type=Path, required=True, nargs=2)
    parser.add_argument('--fit-sha256', required=True, nargs=2)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--stage', action='store_true')
    group.add_argument('--stage-sha256')
    args = parser.parse_args()
    torch.set_num_threads(1)
    info, blobs = checkpoints(args.base, args.folder, args.fit, args.fit_sha256, args.stage_sha256)
    if not args.stage:
        info.update(query_panel.report(
            args.base, args.folder, candidate_factory=lambda base, arm: blobs[arm],
            note='Fitted final policy weight minus frozen parent. E570 CPU controls reused. Paired by opening.'))
    print(json.dumps(info, allow_nan=False))
