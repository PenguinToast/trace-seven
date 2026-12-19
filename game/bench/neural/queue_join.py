"""E491. Time a shared board cast over complete audited E470 stock phases.

The prior-gradient and high fan-in checks run in a disposable process
before either arm. Timed children have no digest hooks in the PPO loop.
"""
import argparse
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import queue_integrated as base
from queue_integrated import digest, require

TAPE = 'b0-0013'
DEAL = 402
ARMS = ('ordinary', 'shared')


def order(slot):
    require(type(slot) is int and slot in (0, 1), 'wrong cast slot')
    return ARMS[::-1] if slot else ARMS


def cancellation(device):
    """Exercise separate gradient widening and the >256-slot fallback."""
    import torch
    import join_cast
    x = torch.ones(1, 1, 192, device=device, requires_grad=True)
    y = torch.ones_like(x, requires_grad=True)
    prior = torch.ones(1, 1, dtype=torch.bool, device=device)
    with torch.autocast(device, dtype=torch.bfloat16):
        out = join_cast.joined(x, y, prior)
        wide = join_cast.joined(x, y.expand(1, 257, -1), prior)
    require(out[1] is not out[2] and out[1].data_ptr() == out[2].data_ptr()
            and wide[1] is wide[2] and wide[1].dtype == torch.float32, 'wrong board storage')
    prev, left, right = (torch.zeros_like(t) for t in out)
    left[..., 0], right[..., 0] = 256, 1
    left[..., 1], right[..., 1], prev[..., 1] = 2.**32, -(2.**32), 1
    dx, dy = torch.autograd.grad(out, (x, y), (prev, left, right))
    require(dx[0, 0, :2].tolist() == [257., 1.] and dy[0, 0, :2].tolist() == [257., 0.],
            'changed gradient accumulation')


def preflight(slot, exe, device):
    import torch
    import join_probe
    import model
    import reference_model
    import resident

    if device == 'cuda':
        require(torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name()
                and torch.cuda.is_bf16_supported(), 'expected isolated BF16 4090')
    torch.set_num_threads(1)
    torch.manual_seed(487)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    torch.set_float32_matmul_precision('high')
    cancellation(device)
    raw = (base.DATA/'scratch.pt').read_bytes()
    require(digest(raw) == base.PARENT, 'wrong Scratch anchor')
    parent = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(parent['metadata']['teacher_free'] is True, 'wrong ancestry')
    sequences, verified = join_probe.capture(base.DATA/(TAPE+'.json'), exe, [DEAL], decay=.8)
    cache = resident.Resident(sequences, parent['schema'], 16, device, beliefs=False)
    checks = []
    for amp in (True, False):
        ref, _ = join_probe.run(reference_model, parent, cache, device, amp, False)
        actual, counts = join_probe.run(model, parent, cache, device, amp, True)
        join_probe.compare(ref, actual)
        coverage = ref['coverage']
        require(coverage['fallback'] == 'links', 'expected high fan-in')
        checks.append(dict(bf16=amp, compared=len(ref), coverage=coverage, counts=counts))
    return dict(slot=slot, device=device, tape=TAPE, deal=DEAL, verified_rows=verified,
                simulator=digest(exe.read_bytes()), precision='high', checks=checks, cancellation=True)


def phase(slot, arm, exe, smoke):
    require(arm in ARMS, 'unknown cast arm')
    flags = ['--shared-cast'] if arm == 'shared' else []
    with tempfile.TemporaryDirectory(prefix='join-', dir='.neural') as folder:
        root = Path(folder)
        with patch.object(base, 'flags', return_value=flags):
            result = base.phase(root, slot, 'stock', exe, smoke)
        for lane in result['lanes']:
            directory = root/('lane'+str(lane['slot']))
            args = json.loads((directory/'args.json').read_bytes())
            require(args.get('shared_cast', False) is bool(flags), 'wrong shared cast argument')
            for row in lane['updates']:
                marker = json.loads((directory/('%04d.ready.json' % row['iteration'])).read_bytes())
                require(('--shared-cast' in marker['identity']['args']) == bool(flags), 'wrong cast identity')
        return dict(result, arm=arm)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path)
    parser.add_argument('--preflight', action='store_true')
    args = parser.parse_args()
    smoke = args.cpu_smoke is not None
    exe = args.cpu_smoke if smoke else base.EXE
    os.environ.update(TRACE7_POLICY_THREADS='2' if smoke else '6', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', CUBLAS_WORKSPACE_CONFIG=':4096:8')
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    require(digest(exe.read_bytes()) == (base.WINDOWS if smoke else base.SIM), 'wrong simulator')
    if args.preflight:
        print(json.dumps(preflight(args.slot, exe, 'cpu' if smoke else 'cuda'), allow_nan=False), flush=True)
        return
    subprocess.run([sys.executable, '-IB', *sys.argv, '--preflight'], check=True)
    for arm in order(args.slot):
        result = phase(args.slot, arm, exe, smoke)
        print(json.dumps(result, allow_nan=False, separators=(',', ':')), flush=True)


if __name__ == '__main__':
    main()
