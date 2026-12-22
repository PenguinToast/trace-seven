"""E1363. Verify cheaper collection and independent parallel branch replay.

Use the E1362 operator environment. Keep all branch receipts in memory.
No updates, checkpoints, evaluation games or new training registrations.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_cuda as trial
from fork_arena import Recorder, align
import fork_wire


EXPECTED = '08db6b7f54b0414dd01b27fdeea6e03f9e5a0d1b2fa7a76af225d2db4325415f'
BASE = '7ee35e4827106a04db1ce03fd4bdeeb95bd49c885830a4dc9cbab042fb30af79'
TAPE = '2ec4e6289f6135fa8ab6426368b1e5f68e26dc535f9e8ca23e53854a7323a79f'


def replay(work, cuts, workers, compact):
    start = perf_counter()
    fork_wire.referee(work, cuts, workers=workers, compact=compact)
    trial.emit(workers=workers, compact=compact, seconds=perf_counter()-start,
               steps=sum(c['steps'] for c in cuts), passes=sum(c['passes'] for c in cuts))


def run(folder):
    trial.pins()
    raw, work = trial.inputs(folder)
    require(torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name(0)
            and torch.cuda.is_bf16_supported() and torch.cuda.mem_get_info()[0] >= 14*2**30,
            'Expected an available 4090')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    net, _ = trial.learner(raw)
    graphs = trial.inference.RolloutGraphs(net.eval(), True, compact=True)
    observed, seqs, live = trial.collect(work, net, graphs, Recorder(
        trial.GAMES, 'ascent-a/lane0', 0, sparse=True))
    require(observed['behavior'] == BASE and observed['tape'] == TAPE, 'Changed ordinary self-play')
    start = trial.clock()
    values, cuts, extra = trial.fork_batch.supplement(net, trial.FORK, work, live, bf16=True,
                                                       graphs=graphs, workers=6, compact=True)
    end = trial.clock()
    selected = align(live, seqs, values)
    require(len(selected) == len(cuts) == 424 and extra == 24220
            and sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest() == EXPECTED,
            'Changed GPU branch transcripts')
    trial.emit(checked=len(cuts), receipts=EXPECTED, integrated_s=end-start)
    del net, graphs, live, values, seqs, selected
    torch.cuda.empty_cache()
    return work, cuts


def compare(work, cuts):
    # Compare identical receipts and global ordinals. Every timing includes
    # process startup, deck validation and digest readback.
    for workers, compact in [(1, False), (6, False), (6, True), (1, True),
                             (1, True), (6, True), (6, False), (1, False)]:
        replay(work, cuts, workers, compact)
    require(trial.source.base.pin(work) == trial.WORK, 'Changed registrations')
    trial.pins()


if __name__ == '__main__':
    require(os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Use the deterministic Windows CUDA environment')
    with TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
        with trial.device_lock():
            work, cuts = run(Path(temp))
        compare(work, cuts)
