"""Training-only two-round credit for the isolated Traverse comparison.

The ordinary trainer owns all optimizer steps and writes. The operator
binds the assignment and both binaries in the detached training package.
"""
from contextlib import contextmanager
from functools import cache
from hashlib import sha256
import json
import os
from pathlib import Path
from time import perf_counter
from unittest.mock import patch

from checkpoint_window import require
import fork_arena
import fork_resume
import fork_update
import ppo_graph


def digest(data):
    return sha256(data).hexdigest()


def identity(value):
    return digest(json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode())


@cache
def binary(device):
    import fork_settings as cfg
    if device == 'cpu':
        path = Path(os.environ['TRACE7_FORK_SMOKE'])
        require(os.name == 'nt' and path.is_absolute(), 'Expected isolated CPU fixture')
        pin = cfg.WINDOWS
    else:
        require(device == 'cuda' and os.name == 'posix', 'Expected a Linux GPU worker')
        path, pin = Path(cfg.EXE).absolute(), cfg.LINUX
    require(path == path.resolve(strict=True) and path.is_file() and digest(path.read_bytes()) == pin,
            'Unexpected auxiliary simulator')
    return path


def assignment(args, warm):
    import fork_settings as cfg
    lane = args.output.name
    job = args.output.parent.name
    name = f'{job}/{lane}'
    mode, seed, rate, parent, work = cfg.ARMS[name]
    smoke = args.device == 'cpu'
    require(mode in ('single', 'paired') and args.seed == warm['seed'] == seed
            and args.lr == warm['rate'] == rate and warm['shared'] is True
            and (smoke or (warm['parent']['checkpoint'] == parent and warm['workload'] == work))
            and args.epochs == 2 and args.length == 16 and args.runtime == 'bun'
            and args.iterations == (4 if smoke else 240), 'Changed planning assignment')
    return dict(learner=name, mode=mode, pin=cfg.PIN, wave=cfg.WAVE)


def capture(assignment, info, i):
    name, lane = assignment['learner'].split('/')
    require(info['seed'] == f'{name}-{int(lane[-1])}/{i}/0' and info['games'] in (2, 432)
            and info['forced_passes'] and info['current_links'], 'Wrong planning workload')
    return fork_arena.Recorder(info['games'], assignment['learner'], i,
                               sparse=True, single_only=assignment['mode'] == 'single')


def prepare(recorder, assignment, sim, results, checked, sequences, net, graphs, args):
    """Called once after final verification and credit, including all repairs."""
    begin = perf_counter()
    live = recorder.verified(sim, results, checked)
    ready = perf_counter()
    single = assignment['mode'] == 'single'
    require(single == recorder.history.single_only and net._index_mode == 'dense'
            and not any(recorder.history.menus), 'Unexpected policy or capture')
    if single:
        selected = fork_arena.single(live, sequences)
        cost, cuts = None, []
    else:
        prior = net.training
        try:
            values, cuts, cost = fork_resume.supplement(
                net.eval(), binary(args.device), sim.workload, live, bf16=args.bf16,
                graphs=graphs['net'] if graphs else None, workers=min(args.audit_workers, 6))
        finally:
            net.train(prior)
        selected = fork_arena.align(live, sequences, values)
    data = fork_update.stage(sequences, selected, single_only=single)
    openings = [(i, r['tick'], r['offset'], r['prefix'], r['pair'].live, r['pair'].extra,
                 r['pair'].mass, r['pair'].old, r['before'], r['future'])
                for i, r in enumerate(live['data']) if r]
    require(len(openings) == len(selected) == int(data.rows[:, 0].count_nonzero())
            and (single or [c['deal'] for c in cuts] == [r[0] for r in openings]),
            'Lost or duplicated training target')
    report = dict(**assignment, games=len(results), roots=len(openings), rows=len(data.rows),
                  history_s=ready-begin, openings=identity(openings), targets=digest(data.rows.numpy()),
                  common=digest(data.rows[:, [0, 5]].contiguous().numpy()), cost=cost,
                  alternatives=len(cuts), terminals=sum(c['end'] != 'bootstrap' for c in cuts),
                  cuts=identity(cuts) if not single else None)
    report['seconds'] = perf_counter()-begin
    return data, report


@contextmanager
def objective(data, mode, device):
    """Each new epoch pair gets its own fixed targets and new graph captures."""
    require(ppo_graph.update is fork_update.learning.update, 'Changed PPO binding')
    device_data = fork_update.Staged(data.sequences, data.offsets, data.rows.to(device), data.single_only)
    with patch.object(ppo_graph, 'update', fork_update.make_update(device_data, mode)):
        yield
