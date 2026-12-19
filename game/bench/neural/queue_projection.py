"""E464. Matched E456 CUDA projection study. No PPO updates or checkpoint access.

Both slots measure all BF16 minibatches on their ordinary tape and on the
same dense fallback. FP32 measures E456's first, middle and last batches.
The CPU rehearsal audits every layout but times only the FP32 sentinels.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import projection_cuda as trial
from projection_cuda import require


def emit(**record):
    print(json.dumps(record, allow_nan=False), flush=True)


def run_tape(label, slot, exe, device):
    audit, coverage, passes = trial.layouts(trial.DATA/(label+'.json'), exe)
    fallback = coverage['fallback']
    groups = [(list(enumerate(batch)), trial.sentinels(batch)) for batch in passes]
    proof = [[trial.layout_proof(rows, fallback) for rows in pair] for pair in groups]
    audit.pop('workload')
    seconds = audit.pop('seconds')
    capture = dict(audit=audit, coverage=coverage, proof=proof)
    trial.verify_capture(label, capture)
    emit(tape=label, replay_s=seconds, capture=capture)
    failed = False
    for epoch, pair in enumerate(groups):
        for i, rows in enumerate(pair):
            if device == 'cpu' and i == 0:
                continue
            result = trial.measure(slot, epoch, rows, fallback, proof[epoch][i],
                                   device=device, bf16=i == 0)
            exact = all(v['exact'] == len(rows) for v in result['comparisons'].values())
            require(exact or fallback == 'none', 'Dense fallback drifted')
            failed |= i == 0 and not exact
            emit(tape=label, **result)
    return failed


def run(slot, cpu_smoke=None):
    os.environ.update(TRACE7_POLICY_THREADS='1', OMP_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', CUBLAS_WORKSPACE_CONFIG=':4096:8')
    import torch
    import link_reduce
    device = 'cpu' if cpu_smoke else 'cuda'
    exe = cpu_smoke or Path(trial.EXE)
    binary = sha256(exe.read_bytes()).hexdigest()
    if device == 'cuda':
        require(binary == trial.SIM and torch.cuda.device_count() == 1,
                'Expected E459 and one isolated CUDA device')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    torch.set_float32_matmul_precision('high')
    counts = link_reduce.prove(device)
    require(counts == dict(ordered=8, fallback=4), 'Incomplete link preflight')
    emit(experiment='E464', device=device, simulator=binary, slot=slot,
         matmul='high', warm=trial.WARM, preflight=counts)
    rejected = []
    for label in (trial.TAPES[slot], trial.FALLBACK):
        if run_tape(label, slot, exe, device):
            rejected.append(label)
    status = 'cpu-smoke' if cpu_smoke else ('rejected' if rejected else 'passed')
    emit(status=status, bf16_drift=rejected)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, required=True, choices=(0, 1))
    parser.add_argument('--cpu-smoke', type=Path, metavar='LOCAL_EXE')
    args = parser.parse_args()
    run(args.slot, args.cpu_smoke)
