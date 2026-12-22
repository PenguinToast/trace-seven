"""E1342. Collect short, audited two-round supervision from ordinary games."""
from pathlib import Path
import sys
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_coupling
import fork_rehearsal as pilot
import fork_surrogate
import fork_wire
import learning


class Capture:
    """Retain only actual seat histories and their order, independent of later forks."""
    def __init__(self, games):
        self.sequences = [learning.Sequence([], None, []) for _ in range(2*games)]
        self.order = [[] for _ in range(games)]

    def append(self, game, tick, row, action, old, value, hidden):
        side = int(row[4])
        require(side in (0, 1) and len(self.order[game]) == tick, 'Misordered seat')
        seq = self.sequences[2*game+side]
        self.order[game].append((side, len(seq.rows)))
        selected = row.copy()
        selected[2] = action
        seq.rows.append(selected)
        seq.behavior.append((old, value, hidden.numpy().copy()))

    def credit(self, live):
        for i, (order, trace, end) in enumerate(zip(self.order, live['trace'], live['ends'], strict=True)):
            seats = self.sequences[2*i:2*i+2]
            require(end['i'] == i and end['winner'] in pilot.base.SEATS
                    and [seats[s].rows[k][2] for s, k in order] == trace, 'Wrong accepted history')
            for side, seq in zip(pilot.base.SEATS, seats, strict=True):
                seq.result = 1 if end['winner'] == side else -1
                learning.credit(seq, .8, .95)

    def align(self, live, values):
        selected = []
        for i, info in enumerate(live['data']):
            if 'tick' not in info:
                continue
            side, k = self.order[i][info['tick']]
            seq = self.sequences[2*i+1]
            require(side == 1 and fork_surrogate.target(seq, k) == info['future']
                    and seq.behavior[k][1] == info['before'], 'Different live decision or target')
            selected.append((seq, k, info['pair'], values[i]))
        require(len(values) == len(selected), 'Unexpected shadow target')
        return selected


def plan(live, i):
    root = live['data'][i]
    t = root['tick']
    trace = live['trace'][i]
    require(trace[t] == root['pair'].live and root['pair'].extra != trace[t]
            and root['prefix'] == root['observed'].hexdigest(), 'Wrong original action')
    return fork_wire.Prefix(i, (*trace[:t], root['pair'].extra), root['turn'], root['observed'])


@torch.inference_mode()
def supplement(net, exe, work, live, *, bf16=False, graphs=None, workers=1, compact=False):
    """Gather separate continuation labels. No shadow rows enter live PPO histories."""
    ids = [i for i, root in enumerate(live['data']) if 'tick' in root]

    def drive(plans, answer):
        return fork_wire.drive(exe, work, plans, answer, workers=workers, compact=compact)

    return attempt(net, live, ids, drive, bf16=bf16, graphs=graphs)


@torch.inference_mode()
def attempt(net, live, ids, drive, *, bf16, graphs, restartable=False):
    """Evaluate a selected batch from verified opening memories in original deal order."""
    require(not net.training and (graphs is None or (graphs.net is net and graphs.bf16 == bf16)),
            'Expected the evaluation policy and matching precision')
    policy = pilot.base.Forward(net, graphs, len(live['data']), optimized=True)
    plans = [plan(live, i) for i in ids]
    clocks = {}
    for i in ids:
        root = live['data'][i]
        policy._history[2*i:2*i+2].copy_(root['after'])
        clocks[i] = root['clocks'].restart() if restartable else root['clocks']
    forecasts = {}
    seen = 0

    def answer(rows, pending):
        nonlocal seen
        seen += len(rows)
        logits, values, _, _ = policy.step(rows, bf16=bf16)
        # One readback per frame including all bootstrap forecasts. A view
        # into the graph's output would be overwritten by its next replay.
        scores = torch.cat((logits.float().log_softmax(-1), values[:, None]), dim=1).cpu().numpy()
        logp, values = scores[:, :-1], scores[:, -1]
        replies, variable, menus = {}, [], []
        for j, item in enumerate(rows):
            i = item['i']
            r = pilot.raw(item)
            if i not in pending:
                require(i not in forecasts and -1 <= values[j] <= 1, 'Invalid final forecast')
                forecasts[i] = float(values[j])
            elif r[1] == 1:
                replies[i] = 0
            else:
                variable.append((i, r))
                menus.append(logp[j, :r[1]])
        if menus:
            for (i, r), p in zip(variable, fork_coupling.masses(menus), strict=True):
                replies[i] = clocks[i].choose(r, p[:r[1]])
        return replies

    cuts = drive(plans, answer) if plans else []
    require([c['deal'] for c in cuts] == ids, 'Missing auxiliary continuation')
    accepted = set()
    for cut in cuts:
        i, end = cut['deal'], cut['end']
        require((i in forecasts) == (end == 'bootstrap'), 'Expected one receipt per branch')
        if restartable and end == 'retired':
            continue
        require(end in fork_wire.ENDS, 'Invalid end of continuation')
        accepted.add(i)
        if end != 'bootstrap':
            forecasts[i] = 1. if end == 'runner' else -1.
    require(set(forecasts) == accepted, 'Unverified target')
    return forecasts, cuts, seen


def collect(net, exe, work, seed, *, evidence=None):
    history = Capture(pilot.N)
    begin = perf_counter()
    live = pilot.rollout(net, work, seed, record=history.append, evidence=evidence)
    history.credit(live)
    done = perf_counter()
    values, cuts, count = supplement(net, exe, work, live)
    selected = history.align(live, values)
    metrics = dict(roots=len(selected), ordinary=live['rows'], extra=count,
                   bootstrap=sum(c['end'] == 'bootstrap' for c in cuts),
                   ordinary_s=round(done-begin, 3), branch_s=round(perf_counter()-done, 3))
    return history.sequences, selected, metrics, live['digests'], cuts
