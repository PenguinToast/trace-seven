"""E505. Compare separate and fused board gathers on the E470 combined path.

The fused-gradient and high fan-in checks run in a disposable process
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
ARMS = ('ordinary', 'fused')


def order(slot):
    require(type(slot) is int and slot in (0, 1), 'wrong gather slot')
    return ARMS[::-1] if slot else ARMS


def preflight(slot, exe, device):
    import torch
    import gather_sum
    import gather_probe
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
    proof = gather_sum.prove(device)
    raw = (base.DATA/'scratch.pt').read_bytes()
    require(digest(raw) == base.PARENT, 'wrong Scratch anchor')
    parent = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(parent['metadata']['teacher_free'] is True, 'wrong ancestry')
    sequences, verified = gather_probe.capture(base.DATA/(TAPE+'.json'), exe, [DEAL], decay=.8)
    cache = resident.Resident(sequences, parent['schema'], 16, device, beliefs=False)
    checks = []
    for amp in (True, False):
        ref, _ = gather_probe.run(reference_model, parent, cache, device, amp, False)
        actual, counts = gather_probe.run(model, parent, cache, device, amp, True)
        gather_probe.compare(ref, actual)
        coverage = ref['coverage']
        require(coverage['fallback'] == 'links', 'expected high fan-in')
        checks.append(dict(bf16=amp, compared=len(ref), coverage=coverage, counts=counts))
    return dict(slot=slot, device=device, tape=TAPE, deal=DEAL, verified_rows=verified,
                simulator=digest(exe.read_bytes()), precision='high', checks=checks, proof=proof)


def phase(slot, arm, exe, smoke):
    require(arm in ARMS, 'unknown gather arm')
    mode = 'submit' if smoke else 'both'
    fused = arm == 'fused'
    flags = base.flags(mode) + (['--fused-board-sum'] if fused else [])
    with tempfile.TemporaryDirectory(prefix='gather-', dir='.neural') as folder:
        root = Path(folder)
        with patch.object(base, 'flags', return_value=flags):
            result = base.phase(root, slot, mode, exe, smoke)
        for lane in result['lanes']:
            directory = root/('lane'+str(lane['slot']))
            args = json.loads((directory/'args.json').read_bytes())
            require(args.get('fused_board_sum', False) is fused, 'wrong gather argument')
            for row in lane['updates']:
                marker = json.loads((directory/('%04d.ready.json' % row['iteration'])).read_bytes())
                require(('--fused-board-sum' in marker['identity']['args']) == fused
                        and marker['log'][-1]['gather_sum']['enabled'] is fused, 'wrong gather identity')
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
