"""Evaluate E601's 16-channel cross-attention reads on the fixed E570 engine.

From game/ with one CPU thread, stage once using --stage --exe SIM. After
the two E570 panels, use --stage-sha256 DIGEST to verify the challengers.
The padded evaluation copies preserve the original wire and weight shapes.
Use them for strength only. They cannot measure the smaller network's speed.
"""
import argparse
from copy import deepcopy
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from merge_queries import score
import model
from narrow_reads import fit_reads
import query_panel
import update_transfer as transfer


HEADS, SIZE, ORIGINAL = 8, 16, 24
JOB = 'ppo-428-a'
EXE = '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191'


@torch.inference_mode()
def pad_read(small, target):
    """Embed each Q/K/V separately. Put zeros in the matching output columns."""
    w, k = target.query.in_features, small.query.out_features
    require(0 < k < w and w % HEADS == k % HEADS == 0 and
            all(layer.weight.shape == (rows, cols) and layer.bias.shape == (rows,)
                for block, width in ((target, w), (small, k))
                for layer, rows, cols in ((block.query, width, w), (block.kv, 2*width, w),
                                          (block.out, w, width))), 'Wrong projection shape')
    n, m = k//HEADS, w//HEADS
    for src, dst, banks, scale in ((small.query, target.query, 1, (m/n)**.5),
                                   (small.kv, target.kv, 2, 1.)):
        for original, padded in ((src.weight, dst.weight), (src.bias, dst.bias)):
            # A width-m softmax divides by sqrt(m) instead of sqrt(n).
            # Scale both the query matrix and its bias before the dot product.
            padded.zero_().view(banks, HEADS, m, -1)[:, :, :n].copy_(
                original.reshape(banks, HEADS, n, -1)*scale)
    target.out.weight.zero_().view(w, HEADS, m)[:, :, :n].copy_(small.out.weight.reshape(w, HEADS, n))
    target.out.bias.copy_(small.out.bias)


def provenance(arm):
    return dict(source=query_panel.PARENTS['span-'+arm]['checkpoint'], evaluation_only=True,
                heads=HEADS, channels=SIZE, padded=ORIGINAL, reads=[0, 2],
                calibration=transfer.ORDERED[JOB], lane=0, update=0, exe=EXE)


def checked_parent(base, arm):
    raw = (base/(arm+'.pt')).read_bytes()
    require(sha256(raw).hexdigest() == provenance(arm)['source'], 'Changed E570 parent')
    return raw


@torch.inference_mode()
def build(base, arm, files, exe, folder):
    raw = checked_parent(base, arm)
    spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    parent, data = model.load(BytesIO(raw), spec, 'cpu')
    require(data['config'] == dict(width=192, depth=3, mechanics=True)
            and data['metadata']['teacher_free'] is True and list(parent._board_reads) == [0, 2]
            and spec['profile'] == 'manual-compact-9-pass', 'Unexpected E475 policy')
    parent.eval().requires_grad_(False)
    fits, calibration = fit_reads(parent, files, exe, folder)
    small = deepcopy(parent)
    energy = [fit.narrow(small.blocks[i], SIZE) for i, fit in fits.items()]
    for i in parent._board_reads:
        pad_read(small.blocks[i], parent.blocks[i])
    data.pop('optimizer')
    data['model'] = parent.state_dict()
    data['metadata']['head_panel'] = provenance(arm)
    buffer = BytesIO()
    torch.save(data, buffer)
    blob = buffer.getvalue()
    restored, check = model.load(BytesIO(blob), spec, 'cpu')
    require('optimizer' not in check and check['metadata']['head_panel'] == provenance(arm),
            'Incorrect evaluation checkpoint')
    # Replay different deals from the other lane. Compare the actual round-tripped
    # copy with the unfurled 16-channel model, carrying each seat's own state.
    comparison = score(files, exe, folder, dict(parent=small, padded=restored.eval()), 32)
    comparison.pop('cpu_s')
    for seat in ('corp', 'runner'):
        row = comparison[seat]['padded']
        require(abs(row['kl']) < 1e-9 and row['tv95'] < 1e-5 and row['value_rms'] < 1e-5,
                'Padding changed the compact predictions')
    return blob, dict(**provenance(arm), checkpoint=sha256(blob).hexdigest(), fit=calibration,
                      energy=energy, check_lane=1, comparison=comparison)


def stage(base, folder, exe):
    require(not folder.exists(), 'Choose a fresh staging directory')
    with exe.open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest() == EXE, 'Expected E556 simulator')
    files = transfer.inputs(JOB, Path('.neural'))
    rows, blobs = {}, {}
    with tempfile.TemporaryDirectory(dir=folder.parent) as tmp:
        for arm in 'ab':
            blobs[arm], rows[arm] = build(base, arm, files, exe, Path(tmp))
    folder.mkdir()
    for arm, blob in blobs.items():
        with (folder/(arm+'.pt')).open('xb') as out:
            out.write(blob)
    raw = json.dumps(rows, sort_keys=True, indent=2, allow_nan=False).encode()
    with (folder/'stage.json').open('xb') as out:
        out.write(raw)
    return sha256(raw).hexdigest()


def candidates(folder, digest):
    raw = (folder/'stage.json').read_bytes()
    require(sha256(raw).hexdigest() == digest, 'Changed calibration receipt')
    rows = json.loads(raw)
    require(set(rows) == {'a', 'b'}, 'Incomplete calibration')

    def candidate(base, arm):
        checked_parent(base, arm)
        row = rows[arm]
        blob = (folder/(arm+'.pt')).read_bytes()
        require(all(row[key] == value for key, value in provenance(arm).items())
                and sha256(blob).hexdigest() == row['checkpoint'], 'Wrong compact challenger')
        return blob

    return candidate


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--exe', type=Path)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--stage', action='store_true')
    group.add_argument('--stage-sha256')
    args = parser.parse_args()
    require(bool(args.exe) == args.stage, 'Use --exe only and always with --stage')
    query_panel.check_base(args.base)
    if args.stage:
        torch.set_num_threads(1)
        torch.set_num_interop_threads(1)
        digest = stage(args.base, args.folder, args.exe)
        read = candidates(args.folder, digest)
        print(json.dumps(dict(stage=digest, checkpoints={
            arm: sha256(read(args.base, arm)).hexdigest() for arm in 'ab'})))
    else:
        factory = candidates(args.folder, args.stage_sha256)
        result = query_panel.report(args.base, args.folder, candidate_factory=factory,
                                    note='16 minus 24 channels per head on each board read. '
                                         'E570 CPU controls reused. Paired by opening.')
        print(json.dumps(dict(stage=args.stage_sha256, **result), allow_nan=False))
