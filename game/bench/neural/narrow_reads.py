"""Fit narrower cross-attention heads to a frozen Scratch parent, on CPU only."""
import argparse
from contextlib import ExitStack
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
from kv_rank import calibrate
from merge_queries import score
import model
import update_transfer as transfer


def factors(left, right, size):
    """Minimize the product error for independent left and right second moments.

    Whiten the left vectors, keep the directions with the largest expected
    squared dot products, and undo the whitening on the right vectors.
    """
    width = left.size(-1)
    require(left.shape == right.shape and 0 < size <= width, 'Incompatible moments or width')
    e, u = torch.linalg.eigh(left)
    # A head can be constant in some directions, particularly on small fits.
    scale = e.clamp_min(e.amax(-1, keepdim=True).clamp_min(1e-12)*1e-10).sqrt().unsqueeze(-2)
    root = (u * scale) @ u.mT
    inverse = (u / scale) @ u.mT
    energy, axes = torch.linalg.eigh(root @ right @ root)
    axes = axes[..., -size:]
    ratio = energy[..., -size:].sum() / energy.sum().clamp_min(1e-30)
    return inverse @ axes, root @ axes, float(ratio)


class Read:
    """One set of small matrices per head. No hidden card labels or outcomes."""
    def __init__(self, block):
        self.width = w = block.query.out_features // 8
        self.query = torch.zeros((8, w, w), dtype=torch.double)
        self.key = torch.zeros_like(self.query)
        self.value = torch.zeros_like(self.query)
        self.total = torch.zeros((8, w), dtype=torch.double)
        self.rows = self.live = 0

    def before(self, block, args):
        latent, inputs, valid = args
        q = block.query(block.norm(latent)).double().reshape(-1, 8, self.width).transpose(0, 1)
        self.query.add_(q.mT @ q)
        # Subtract each menu's mean key. Its logit offset cancels under softmax.
        k = block.kv(inputs).chunk(2, -1)[0].double().masked_fill(~valid[..., None], 0.)
        mean = k.sum(1, keepdim=True) / valid.sum(1)[:, None, None]
        active = (k-mean)[valid].reshape(-1, 8, self.width).transpose(0, 1)
        self.key.add_(active.mT @ active)
        self.live += active.size(1)

    def pooled(self, module, args):
        # The value projection is linear, so compress the distribution after
        # the masked average, weighted by the outgoing map of this head.
        x = args[0].double().reshape(-1, 8, self.width).transpose(0, 1)
        self.total.add_(x.sum(1))
        self.value.add_(x.mT @ x)
        self.rows += x.size(1)

    def narrow(self, block, size):
        require(self.live and self.rows, 'Missing observations')
        q, k, logits = factors(self.query/self.rows, self.key/self.live, size)
        mean = self.total / self.rows
        cov = self.value / self.rows - mean[..., None] * mean[:, None, :]
        out = block.out.weight.double().T.reshape(8, self.width, -1)
        v, o, values = factors(cov, out @ out.mT, size)
        # Attention now divides by sqrt(size). Balance the two factors for
        # each dot product without changing their product.
        def balance(a, b):
            ratio = (b.norm(dim=1, keepdim=True)/a.norm(dim=1, keepdim=True)).sqrt()
            return a * ratio, b / ratio
        q, k = balance(q, k)
        v, o = balance(v, o)
        q *= (size/self.width)**.5
        q, k, v, o = [torch.block_diag(*part.unbind()) for part in (q, k, v, o)]
        out = block.out.weight.double()
        weight = out @ o
        bias = block.out.bias.double() + (out - weight @ v.T) @ mean.flatten()
        block.out = linear(weight, bias)
        block.query = project(block.query, q)
        block.kv = project(block.kv, torch.block_diag(k, v))
        return dict(logits=logits, values=values)


def linear(weight, bias):
    layer = nn.Linear(weight.size(1), weight.size(0))
    layer.weight.copy_(weight)
    layer.bias.copy_(bias)
    return layer.eval().requires_grad_(False)


def project(layer, transform):
    return linear(transform.T @ layer.weight.double(), transform.T @ layer.bias.double())


def fit_reads(parent, files, exe, folder):
    fits = {i: Read(parent.blocks[i]) for i in parent._board_reads}
    with ExitStack() as stack:
        for i, fit in fits.items():
            block = parent.blocks[i]
            stack.enter_context(block.register_forward_pre_hook(fit.before))
            stack.enter_context(block.out.register_forward_pre_hook(fit.pooled))
        _, sample = calibrate(files, exe, folder, parent)
    require(all(fit.rows == 8*sample['rows'] and fit.live == sample['entries'] for fit in fits.values()),
            'Missing attention samples')
    return fits, sample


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
            'Expected a common parent and separate rotations')
    spec = torch.load(BytesIO(a['scratch.pt']), map_location='cpu', weights_only=True)['schema']
    nets = {}
    for key, name in [('parent', 'scratch.pt'), ('updated', 'lane0/0000.pt')]:
        net, state = model.load(BytesIO(b[name]), spec, 'cpu')
        require(state['metadata']['teacher_free'] is True and spec['profile'] == 'manual-compact-9-pass'
                and net.width == 192 and list(net._board_reads) == [0, 2], 'Unexpected model')
        nets[key] = net.eval().requires_grad_(False)
    with tempfile.TemporaryDirectory(dir=root) as folder:
        fits, sample = fit_reads(nets['parent'], a, exe, Path(folder))
        energy = {}
        for size in (16, 12, 8):
            net = nets[str(size)] = deepcopy(nets['parent'])
            energy[str(size)] = [fit.narrow(net.blocks[i], size) for i, fit in fits.items()]
        check = score(b, exe, Path(folder), nets, 16)
    return dict(exe=binary, parent=transfer.PARENT, calibration=sample, energy=energy, score=check)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require(not args.out.exists(), 'Choose a new output')
    result = run(args.exe)
    with args.out.open('x') as output:
        json.dump(result, output, indent=2, allow_nan=False)
    print(json.dumps(result, allow_nan=False))
