"""E1365. Match the two independent training paths to the E1362 GPU update.

Run fork_controls_cuda.py with the E1363 environment and E1364 binary.
Use separate rollouts, separate optimizer loads and no shared proposal data.
"""
import gc
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_arena
import fork_cuda as trial
import fork_parallel as pinned
import fork_resume
import fork_update


EXE = trial.FORK.parents[2]/'fork-e1364/release/trace7-sim.exe'
PIN = '6abb908f2d794b2db6c8a73096ad5c85e88e22e3a598789de38030cf4213d68f'
STATES = {'single': 'b5910879d19626be7391f55a505877d4fdf0bea0772fa960ae94ab583873c854',
          'paired': 'feda828ef36273647fa9c34afbe7de3209992099b10f36dd6f2fe38d3f377ba2'}


def collect(raw, work, mode):
    single = mode == 'single'
    net, _ = trial.learner(raw)
    graphs = trial.inference.RolloutGraphs(net.eval(), True, compact=True)
    recorder = fork_arena.Recorder(trial.GAMES, 'ascent-a/lane0', 0, sparse=True, single_only=single)
    proof, seqs, live = trial.collect(work, net, graphs, recorder)
    require(proof['behavior'] == pinned.BASE and proof['tape'] == pinned.TAPE, 'Changed ordinary rollout')
    if single:
        require(not any(recorder.history.options) and all(
            not {'clocks', 'after', 'observed'}.intersection(r) for r in live['data']),
            'Single control retained alternative inputs')
        selected = fork_arena.single(live, seqs)
    else:
        values, cuts, cost = fork_resume.supplement(net, EXE, work, live, bf16=True, graphs=graphs, workers=6)
        require(not cost['replayed'] and cost['native']['rows'] == 24220 and
                sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest() == pinned.EXPECTED,
                'Changed alternate lines')
        trial.emit(branches=cost)
        selected = fork_arena.align(live, seqs, values)
    require(len(selected) == 424, 'Wrong opening count')
    rows = fork_update.stage(seqs, selected, single_only=single).rows
    live_hash = sha256(rows[:, [0, 5]].contiguous().numpy()).hexdigest()
    trial.emit(mode=mode, common=live_hash, targets=sha256(rows.numpy()).hexdigest())
    return seqs, selected, proof, live_hash


def run(folder):
    trial.pins()
    require(trial.source.base.pin(EXE) == PIN and torch.cuda.device_count() == 1 and
            '4090' in torch.cuda.get_device_name(0) and torch.cuda.is_bf16_supported()
            and torch.cuda.mem_get_info()[0] >= 14*2**30, 'Expected E1364 binary and an available 4090')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    raw, work = trial.inputs(folder)
    controls = []
    for mode, expected in STATES.items():
        seqs, selected, proof, labels = collect(raw, work, mode)
        gc.collect()
        torch.cuda.empty_cache()
        result = trial.train(folder, raw, seqs, selected, proof, mode, single_only=mode == 'single')
        require(result['digest'] == expected, 'Did not reproduce the E1362 update')
        controls.append((proof, labels, result['start'], result['order']))
        del seqs, selected, result
        gc.collect()
        torch.cuda.empty_cache()
    require(controls[0] == controls[1] and trial.source.base.pin(EXE) == PIN
            and trial.source.base.pin(work) == trial.WORK, 'Different inputs or schedule')
    trial.pins()
    trial.emit(checked=list(STATES), common=controls[0][1])


if __name__ == '__main__':
    require(os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Use the deterministic Windows CUDA environment')
    with trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
        run(Path(temp))
