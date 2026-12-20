"""Compress the two Scratch board reads on CPU. Fit and score on different rotations."""
import argparse
from copy import deepcopy
from hashlib import file_digest
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile

import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from merge_queries import score
import model
from native_forward import Forward
from native_replay import replay
import update_transfer as transfer


class Moments:
    """Accumulate features after link aggregation and normalization, excluding all padding."""
    def __init__(self, width):
        self.sum = torch.zeros(width, dtype=torch.float64)
        self.product = torch.zeros(width, width, dtype=torch.float64)
        self.count = 0

    def observe(self, module, args):
        _, options, valid = args
        x = options[valid].double()
        self.sum.add_(x.sum(0))
        self.product.addmm_(x.T, x)
        self.count += len(x)

    def compress(self, linear, rank):
        """Principal output subspace of this read, with an exact mean via its bias."""
        require(self.count and 0 < rank < linear.in_features, 'Invalid calibration or rank')
        mean = self.sum / self.count
        cov = self.product / self.count - torch.outer(mean, mean)
        weight = linear.weight.double()
        values, axes = torch.linalg.eigh(weight @ cov @ weight.T)
        require(values.sum() > 0, 'Degenerate features')
        out = axes[:, -rank:]
        down = out.T @ weight
        bias = linear.bias.double() + (weight - out @ down) @ mean
        a = nn.Linear(linear.in_features, rank, bias=False)
        b = nn.Linear(rank, linear.out_features)
        a.weight.copy_(down)
        b.weight.copy_(out)
        b.bias.copy_(bias)
        return nn.Sequential(a, b).eval().requires_grad_(False), float(values[-rank:].sum()/values.sum())


def calibrate(files, exe, folder, parent):
    path = folder/'fit.json'
    for suffix in ('.json', '.choices.json', '.audit.json'):
        path.with_suffix(suffix).write_bytes(files['lane0/0000'+suffix])
    fit = Moments(parent.width)
    # Both cross reads receive the same pieces and legal move vectors.
    actor = Forward(parent, None, 432, optimized=True)
    keep = set(range(0, 430, 32))
    seen = dict.fromkeys(keep, 0)

    def collect(frame):
        batch = [row for row in frame if row['i'] in keep]
        if batch:
            actor.step(batch, bf16=False)
            for row in batch:
                seen[row['i']] += 1

    with parent.blocks[0].register_forward_pre_hook(fit.observe):
        proof = replay(path, exe, observe=collect)
    choices = json.loads(files['lane0/0000.choices.json'])
    require(proof['complete'] == 432 and all(n == len(choices[i]) for i, n in seen.items()),
            'Incomplete calibration')
    return fit, dict(games=len(keep), verified=proof['complete'], rows=sum(seen.values()), entries=fit.count)


@torch.inference_mode()
def run(exe):
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    with exe.open('rb') as stream:
        binary = file_digest(stream, 'sha256').hexdigest()
    root = Path('.neural')
    a, b = [transfer.inputs(job, root) for job in ('ppo-428-a', 'ppo-428-b')]
    require(a['scratch.pt'] == b['scratch.pt'] and
            json.loads(a['lane0/0000.json'])['seed'] != json.loads(b['lane1/0000.json'])['seed'],
            'Expected one parent and independent rotations')
    spec = torch.load(BytesIO(a['scratch.pt']), map_location='cpu', weights_only=True)['schema']
    nets = {}
    for key, name in [('parent', 'scratch.pt'), ('updated', 'lane0/0000.pt')]:
        net, state = model.load(BytesIO(b[name]), spec, 'cpu')
        require(state['metadata']['teacher_free'] is True and spec['profile'] == 'manual-compact-9-pass'
                and net.width == 192 and list(net._board_reads) == [0, 2], 'Unexpected model')
        nets[key] = net.eval().requires_grad_(False)
    with tempfile.TemporaryDirectory(dir=root) as folder:
        fit, sample = calibrate(a, exe, Path(folder), nets['parent'])
        variance = {}
        for rank in (96, 64, 32):
            net = nets[str(rank)] = deepcopy(nets['parent'])
            retained = variance[str(rank)] = []
            for i in net._board_reads:
                block = net.blocks[i]
                block.kv, ratio = fit.compress(block.kv, rank)
                retained.append(ratio)
        check = score(b, exe, Path(folder), nets, 16)
    return dict(exe=binary, parent=transfer.PARENT, calibration=sample, variance=variance, score=check)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require(not args.out.exists(), 'Choose a new output')
    report = run(args.exe)
    with args.out.open('x') as output:
        json.dump(report, output, indent=2, allow_nan=False)
    print(json.dumps(report, allow_nan=False))
