"""E541. Fixed versus rotating same-age Scratch peers on the E475 queue.

Keep the learner, frozen peers and held-out Past separate. Both lanes start
with E428 A0's weights and moments at 3e-6. Every update audits both seats
in full and optimizes just the learner's seats, twice. Smoke uses the same
eight-deal prefixes as the E538 pilot, including its complete peer cycle.
"""
from contextlib import contextmanager
from hashlib import sha256
import inspect
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel_pair_proof as proof
import queue_warm as warm
from queue_warm import PAST, PAST_SHA, ROUNDS, curve, driver, pair, queue, require


SEEDS = {'peer-a': (743, 743), 'peer-b': (751, 751), 'peer-c': (757, 757), 'peer-d': (761, 761)}
TREATMENT = {'peer-a': 1, 'peer-b': 0, 'peer-c': 1, 'peer-d': 0}
PARENTS = dict.fromkeys(SEEDS, warm.PARENTS['warm-a'])
EXE = '.neural/progress-e534'
SIM = '7bee247bf6e4615cc49b920c7945ba12ab7b6743df20caa629df15b498cbc028'
SCRIPTS = warm.SCRIPTS | {
    'native.py': '59a970b656ff3a8196a86deacc5d4e5195119c5cd883fc53e0b6e9e2fdc85ea0',
    'warm_rate.py': '71d46cceb0d6fdef7473060ec4ef16233bd858ea1e2bb1b75d29811f67828b56',
    'peer_league.py': 'f69c1cb4d357262580be796f09ea6b594c6862dcf8c2b97806d78967dafdbb39',
    'peer_sources.py': '07f1d66da3dbe6aeded0ebce0198780792932df8442b66f6207041db4e8dcb14',
    'lagged_actors.py': '41ae92284a5055544cf831d1f1b7b289ba1fe2f5676badf7991855165325ab16',
    'lagged_credit.py': 'f3a401e6e103dc824c8cd130033d947ffd1abf92af2d0ce9d823e3f8f1d0d3c4',
    'peer_proof.py': '7b375a11e9c8f99279e1f5c01b3634ff6c2dad50c1a7c038d2f3d4aefb3a6876',
    'lagged_proof.py': '08a8ccde58338ed9fb780b8f5505f7149d05ad6abe1c3955522c2653ba4223b8',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('peer-a', '2b3e8de51af537cd893e9da0aedd9b289357240da851f50b6f8e017adc36e457'),
    ('peer-b', 'be3f3faa60ac9a8dfcd8a0b2bfc27b1d8fd143d9308d881a56fb8014434f3e74'),
    ('peer-c', '76c0acc89e7e264aed2430111aeacb5b97229ccc0a106a324f928dd3790e310d'),
    ('peer-d', '77e0970a35ee66bdbf505bb606def768ae1341fb99161b952a2c552768c7e3c5'),
) for i in (0, 1)}
PILOTS = {
    'peer-a': '0991272676a205a19ece2c39fb6114af7f9bbc9ed82a2347214a44adf61aaecb',
    'peer-b': 'e9e9a22e31e10b8781834b3a2fbaf514bd6acc273ff89d5f44c95a675d266403',
    'peer-c': '12953eb3b6832a837c3c54cfe45a6768a01cad5bad925a44561d87d9600e6715',
    'peer-d': '4ffc2f01b71d0d78b358a12091f19f4064060df165084f3f042d4c785b33978a',
}


def job(argv):
    with patch.object(warm, 'SEEDS', SEEDS):
        return warm.job(argv)


def _prefix(adapter, lane, count, smoke):
    """Bind every retained timer, including retired checkpoints, to this lane."""
    from peer_proof import check

    name = lane.parent.name
    slot = ('lane0', 'lane1').index(lane.name)
    seed = SEEDS[name][slot]
    workload = queue.digest(lane.parent/(lane.name+'-workload.json'))
    record = adapter.assignment(seed, lane.name, workload)
    require(workload == (PILOTS[name] if smoke else WORKLOADS[f'{name}-{slot}'])
            and record['parent']['checkpoint'] == PARENTS[name] == queue.digest(lane.parent/'scratch.pt')
            and record['rate'] == adapter.BASE and record['opening']['rotating'] is (slot == TREATMENT[name]),
            'Changed peer assignment')
    steps = record['parent']['adam_steps']
    for i in range(count):
        log = queue.read(lane/f'{i:04d}.ready.json')['log']
        check(log, seed, lane.name, i, 8 if smoke else 432)
        require(log[-1]['warm_rate'] == record, 'Wrong peer timer in prefix')
        steps += sum(p['backward'] for p in log[-1]['ordered_ppo']['passes'])
    return steps


def _peer_rows(folder, i, n, log, choices):
    """The audited tapes include frozen seats. Bound omitted rows to their games."""
    from peer_proof import check, ROLE_SEED

    seed = SEEDS[folder.parent.name][0]
    info = check(log, seed, folder.name, i, n)
    ranked = sorted(range(n), key=lambda j: sha256(f'scratch-rotation-v1/{ROLE_SEED}/{i}/{j}'.encode()).digest())
    omitted = sum(map(len, choices)) - info['rows']
    # Each registered start offers both seats a mulligan. At least one
    # learner row must remain in each game with a frozen seat.
    require(info['excluded'] <= omitted <= sum(len(choices[j])-1 for j in ranked[:n//4]),
            'Frozen rows outside the audited peer games')
    return info['rows']


def _specialize(fn, *edits):
    """Compile only the named function in memory, retaining its live module hooks."""
    source = inspect.getsource(fn)
    for anchor, replacement in edits:
        require(source.count(anchor) == 1, 'Changed peer queue hook '+anchor)
        source = source.replace(anchor, replacement)
    namespace = {}
    exec(compile(source, fn.__code__.co_filename, 'exec'), fn.__globals__, namespace)
    return namespace[fn.__name__]


@contextmanager
def round_proof():
    """Use the same full-file and repair checks on dense and sparse receipts."""
    verify = _specialize(proof._round, ('steps = sum(map(len, choices))',
                                        'steps = _peer_rows(folder, i, n, log, choices)'))
    with (patch.object(proof, '_peer_rows', _peer_rows, create=True),
          patch.object(proof, '_round', verify), patch.object(curve, '_round', verify)):
        yield


_command = driver._smoke_command


def _smoke_command(*args):
    cmd = _command(*args)
    pos = cmd.index('--parallel')+1
    require(cmd[pos] == '2', 'Changed E475 smoke slots')
    cmd[pos] = '8'
    return cmd


def _smoke_setup(trial, *args):
    # Keep the full registration checks before truncating to the E538 prefix.
    setup = _specialize(_setup, ('slots=2 if args.smoke', 'slots=8 if args.smoke'),
                        ('(2 if args.smoke else 432)', '(8 if args.smoke else 432)'))
    register = _specialize(trial.registration_rounds,
                           ("games=2, parallel=2, pairs=[spec['pairs'][0], spec['pairs'][-1]]",
                            "games=8, parallel=8, pairs=spec['pairs'][:8]"))
    with patch.object(trial, 'registration_rounds', register):
        return setup(trial, *args)


_setup = curve.driver.setup


@contextmanager
def _worker():
    with (patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, PARENTS=PARENTS, SCRIPTS=SCRIPTS,
                         WORKLOADS=WORKLOADS, _prefix=_prefix),
          patch.multiple(pair, EXE=EXE, SIM=SIM), patch.object(driver, '_smoke_command', _smoke_command)):
        yield


def child(folder, slot):
    receipt = queue.receipt

    def commit(path, row):
        from peer_proof import check
        lane = path.parent
        args = row['identity']['args']
        check(row['log'], SEEDS[lane.parent.name][slot], lane.name, int(path.name[:4]),
              8 if args[args.index('--device')+1] == 'cpu' else 432)
        receipt(path, row)

    with _worker(), patch.object(queue, 'receipt', commit):
        return warm.child(folder, slot)


def main(argv):
    job(argv)
    setup = _smoke_setup if argv[-1] == '--smoke' else _setup
    with _worker(), round_proof(), patch.object(curve.driver, 'setup', setup):
        return warm.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
