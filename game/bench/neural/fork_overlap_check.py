"""E1408. Exercise the persistent verifier through recovery, PPO and a reload.

Use the E1365 CUDA environment on a fixed, already studied training batch.
No model, rollout or world leaves the temporary directory.
"""
from contextlib import contextmanager
import gc
from hashlib import sha256
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_arena
from fork_controls_cuda import EXE, PIN, STATES, pinned, trial
import fork_resume
import fork_session
from fork_session_bench import fixture, TARGET
import fork_update
import fork_wire


def proposal(session, net, work, live, graphs, *, overlap):
    start = trial.clock()
    if overlap:
        result = fork_session.supplement(session, net, EXE, work, live, bf16=True, graphs=graphs)
    else:
        result = fork_resume.supplement(net, EXE, work, live, bf16=True, graphs=graphs, workers=6)
    values, cuts, cost = result
    elapsed = trial.clock()-start
    trial.emit(overlap=overlap, seconds=elapsed, cost=cost)
    return values, cuts, {k: cost[k] for k in ('ordinary', 'retired', 'disputed', 'replayed')}


@contextmanager
def faults(session, retire, dispute):
    """Discard one native terminal. Send one bad suffix digest to each independent checker."""
    decode, referee, finish = fork_wire.decode, fork_wire.referee, session.finish

    def discard(*args, **kwargs):
        rows, ends = decode(*args, **kwargs)
        if kwargs['recover'] and retire in ends:
            require(ends[retire]['end'] in fork_wire.SEATS, 'Changed terminal for injection')
            ends[retire]['end'] = 'retired'
        return rows, ends

    def changed(batch):
        return [dict(c, digest='0'*64) if c['deal'] == dispute else c for c in batch]

    def after(work, batch, **kwargs):
        return referee(work, changed(batch) if kwargs['report'] else batch, **kwargs)

    def during(batch):
        return finish(changed(batch) if session.report else batch)

    with patch.object(fork_wire, 'decode', discard), patch.object(fork_wire, 'referee', after), \
            patch.object(session, 'finish', during):
        yield


def exercise(session, net, work, live, seqs, graphs):
    def attempt(data, overlap):
        return proposal(session, net, work, data, graphs, overlap=overlap)

    first = attempt(live, False)
    second = attempt(live, True)
    require(first == second and not second[2]['replayed'], 'Warmup paths disagree')
    values, cuts, _ = second
    fixture(work, cuts)
    # Complete this mixed retry independently under both implementations.
    # Removing the known repair changes native frame shapes, so compare like with like.
    terminal = min((c for c in cuts if c['end'] in fork_wire.SEATS), key=lambda c: c['steps'])['deal']
    known, disputed = [c['deal'] for c in cuts if c['end'] == 'bootstrap'][:2]
    missing = next(i for i, r in enumerate(live['data']) if 'tick' not in r)
    data = dict(live, replayed=sorted([known, missing]))
    with faults(session, terminal, disputed):
        serial = attempt(data, False)
        replay = attempt(data, True)
    cost = replay[2]
    require(serial == replay and cost['ordinary'] == [known] and list(cost['retired']) == [terminal]
            and list(cost['disputed']) == [disputed] and cost['replayed'] == sorted([terminal, known, disputed]),
            'Mismatched replacement boundary or labels')
    def labels(forecast):
        selected = fork_arena.align(live, seqs, forecast)
        return sha256(fork_update.stage(seqs, selected).rows.numpy()).hexdigest()
    require(labels(serial[0]) == labels(replay[0]), 'Changed repair targets')
    trial.emit(known=known, skipped=missing, terminal=terminal, disputed=disputed,
               repaired=labels(replay[0]), shifts=sum(replay[0][i] != v for i, v in values.items()))
    # Run the original clean input again after both types of repair. Only
    # these labels can reach the two disposable PPO epochs below.
    clean = attempt(live, True)
    require(clean == first and labels(clean[0]) == TARGET and session.sealed == 4,
            'Persistent replay changed after a retry')
    return fork_arena.align(live, seqs, clean[0])


def run(folder):
    trial.pins()
    require(trial.source.base.pin(EXE) == PIN and torch.cuda.device_count() == 1 and
            '4090' in torch.cuda.get_device_name() and torch.cuda.is_bf16_supported()
            and torch.cuda.mem_get_info()[0] >= 14*2**30, 'Expected E1364 binary and a free 4090')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    raw, work = trial.inputs(folder)
    net, _ = trial.learner(raw)
    graphs = trial.inference.RolloutGraphs(net.eval(), True, compact=True)
    proof, seqs, live = trial.collect(work, net, graphs, fork_arena.Recorder(
        trial.GAMES, 'ascent-a/lane0', 0, sparse=True))
    require(proof['behavior'] == pinned.BASE and proof['tape'] == pinned.TAPE and not live['replayed'],
            'Changed ordinary rollout')
    with fork_session.Session(6) as session:
        selected = exercise(session, net, work, live, seqs, graphs)
    del graphs, net, live, _
    gc.collect()
    torch.cuda.empty_cache()
    result = trial.train(folder, raw, seqs, selected, proof, 'paired')
    require(result['digest'] == STATES['paired'] and trial.source.base.pin(EXE) == PIN
            and trial.source.base.pin(work) == trial.WORK, 'Different E1365 update or inputs')
    trial.pins()
    trial.emit(verified=result['digest'], targets=TARGET)


if __name__ == '__main__':
    require(len(sys.argv) == 1 and os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Use the deterministic Windows CUDA environment')
    with trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
        run(Path(temp))
