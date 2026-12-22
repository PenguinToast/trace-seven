"""E1428. Carry an audited Runner fork back to the preceding public turn.

Only accepted games and their already verified paired labels may enter.
No future observation, proposed action or value becomes a policy input.
The training objective uses the unchanged seven-column E1342 transport.
"""
from dataclasses import dataclass, replace
from math import isfinite

import torch

from checkpoint_window import require
import fork_update
from plan_features import main_menu


@dataclass(frozen=True)
class Setup:
    # Row positions in the flat sequence table. These exclude the fork itself.
    sequence: int
    turn: int
    positions: tuple
    paired: bool
    terminal: bool


def _main(row):
    return row[1] > 1 and main_menu(row[4:52])


def stage(sequences, selected, schedule, *, device='cpu'):
    """Schedule contains (Runner sequence, preassigned fork round) for every game.

    A missing or delayed intervention must not remove preceding actions from
    the sample. In that case both arms use the actual endpoint at round t+2.
    """
    sequences, selected, schedule = tuple(sequences), tuple(selected), tuple(schedule)
    base = fork_update.stage(sequences, selected)
    runners = {id(s) for s in sequences if s.rows[0][4] == 1}
    forks = {id(s): (i, pair, extra) for s, i, pair, extra in selected}
    require(len(forks) == len(selected) and set(forks) <= runners and runners
            and len(schedule) == len(runners) and {id(s) for s, _ in schedule} == runners,
            'Expect one schedule per Runner and at most one fork')
    setups = []
    for seq, turn in schedule:
        require(type(turn) is int and turn >= 2 and all(r[4] == 1 for r in seq.rows)
                and all(x[6] <= y[6] for x, y in zip(seq.rows, seq.rows[1:])), 'Invalid seat or round')
        mains = [i for i, row in enumerate(seq.rows) if _main(row)]
        end = next((k for k in mains if seq.rows[k][6] >= turn+2), None)
        live = seq.result if end is None else float(seq.behavior[end][1])
        mass, other, paired = 1., live, False
        require(-1 <= live <= 1, 'Invalid setup endpoint')
        if id(seq) in forks:
            i, pair, extra = forks[id(seq)]
            actual = int(seq.rows[i][6])
            require(i in mains and actual >= turn, 'Intervention before its assigned round')
            if actual == turn:
                # pair.mass is the entire sampled stratum. If the ordinary
                # draw missed the favorite, it is the complement's mass.
                mass, other, paired = pair.mass, extra, True
        positions = []
        for i in mains:
            row = seq.rows[i]
            if row[6] != turn-1:
                continue
            pos = base.offsets[id(seq)]+i
            old, before = map(float, seq.behavior[i][:2])
            action = int(row[2])
            require(0 <= action < row[1] and isfinite(old) and old <= 1e-5 and -1 <= before <= 1
                    and base.rows[pos, 0] == 0, 'Invalid or overlapping setup decision')
            # Same action and behavior denominator on both sides. Clipping
            # happens per endpoint, before marginalizing over the later draw.
            base.rows[pos] = torch.tensor([mass, action, action, old, old, live-before, other-before])
            positions.append(pos)
        setups.append(Setup(id(seq), turn, tuple(positions), paired, end is None))
    return replace(base, rows=base.rows.to(device)), setups


def treatment(data, mode):
    """Leave every fork paired. Vary only the labels on preceding decisions."""
    require(not data.single_only and mode in ('root', 'live', 'paired', 'extra'),
            'Unknown setup objective')
    if mode == 'paired':
        return data
    rows = data.rows.clone()
    setup = (rows[:, 0] > 0) & (rows[:, 1] == rows[:, 2])
    if mode == 'root':
        rows[setup] = 0.
    else:
        # Evaluate just one of the two endpoints. Extra is a gradient
        # diagnostic only, never a proposed training policy.
        if mode == 'extra':
            rows[setup, 5] = rows[setup, 6]
        rows[setup, 0] = 1.
    return replace(data, rows=rows)
