"""E1401. Matched cold, persistent and overlapped independent replay.

Run in the E1365 deterministic environment. Only inference on a fixed
policy. No training, checkpoints, new deals or changing the live package.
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
import fork_arena
import fork_batch
from fork_controls_cuda import EXE, PIN, pinned, trial
import fork_session
import fork_update
import fork_wire

TARGET = '7f32348a20bb6c4b935b290f964785f3bb1714d9b857bcd206fc8ff162d1bc8f'


def prefix(c):
    return dict(deal=c['deal'], choices=c['choices'][:c['root']+1], opening=c['opening'])


def fixture(work, cuts):
    require(trial.source.base.pin(work) == trial.WORK and len(cuts) == 424 and
            sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest() == pinned.EXPECTED,
            'Different E1363 workload or replay')


def fixed(work, cuts):
    """Measure both parts separately. No simulated overlap in these timings."""
    fixture(work, cuts)
    packets = list(map(prefix, cuts))
    with fork_session.Session(6) as session:
        for mode in 'cswwsswwsc':
            start = perf_counter()
            opening = None
            if mode == 'c':
                disputes = fork_wire.referee(work, cuts, workers=6, compact=True, report=True)
            elif mode == 's':
                session.begin(work, packets, report=True)
                session.ready()
                opening = perf_counter()-start
                disputes = session.finish(cuts)
            else:
                disputes = session.whole(work, cuts, report=True)
            require(not disputes, 'Different replay')
            trial.emit(mode=mode, elapsed=perf_counter()-start, prefix=opening)


def integrated(folder):
    trial.pins()
    require(trial.source.base.pin(EXE) == PIN and torch.cuda.device_count() == 1 and
            '4090' in torch.cuda.get_device_name(0) and torch.cuda.is_bf16_supported()
            and torch.cuda.mem_get_info()[0] >= 14*2**30, 'Expected E1364 binary and an available 4090')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    raw, work = trial.inputs(folder)
    net, _ = trial.learner(raw)
    graphs = trial.inference.RolloutGraphs(net.eval(), True, compact=True)
    proof, seqs, live = trial.collect(work, net, graphs, fork_arena.Recorder(
        trial.GAMES, 'ascent-a/lane0', 0, sparse=True))
    require(proof['behavior'] == pinned.BASE and proof['tape'] == pinned.TAPE
            and not live['replayed'], 'Changed ordinary rollout')
    ids = [i for i, r in enumerate(live['data']) if 'tick' in r]

    def drive(plans, answer):
        return fork_wire.provisional(EXE, work, plans, answer, recover=True)

    with fork_session.Session(6) as session:
        # Warm the GPU first, then start the persistent workers. Each mode
        # occupies complementary positions in the six timed repetitions.
        for j, mode in enumerate('cs'+'cws'+'swc'):
            start = trial.clock()
            if mode == 's':
                values, cuts, disputes, timing = fork_session.play(
                    session, net, EXE, work, live, ids, bf16=True, graphs=graphs)
            else:
                values, cuts, rows = fork_batch.attempt(net, live, ids, drive, bf16=True,
                                                        graphs=graphs, restartable=True)
                simulated = perf_counter()
                if mode == 'c':
                    disputes = fork_wire.referee(work, cuts, workers=6, compact=True, report=True)
                else:
                    disputes = session.whole(work, cuts, report=True)
                timing = dict(rows=rows, actor_s=simulated-start, verify_s=perf_counter()-simulated)
            elapsed = trial.clock()-start
            require(not disputes and timing['rows'] == 24220, 'Unexpected recovery')
            fixture(work, cuts)
            selected = fork_arena.align(live, seqs, values)
            table = fork_update.stage(seqs, selected).rows
            require(sha256(table.numpy()).hexdigest() == TARGET, 'Different E1365 targets')
            trial.emit(mode=mode, warmup=j < 2, elapsed=elapsed, **timing)
    trial.pins()
    require(trial.source.base.pin(EXE) == PIN, 'Changed recovery binary')
    trial.emit(receipts=pinned.EXPECTED, targets=TARGET)


if __name__ == '__main__':
    if len(sys.argv) == 2:
        root = Path(sys.argv[1])
        fixed(root/'work.json', json.loads((root/'cuts.json').read_bytes()))
    else:
        require(len(sys.argv) == 1 and os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
                'Use the deterministic Windows CUDA environment')
        with trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
            integrated(Path(temp))
