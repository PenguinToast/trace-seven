"""E1279. Where does first-click credit come from on four post-Reach histories?

Run from operator game/ with CUDA hidden. Use capture SLOT once for
each slot (0..3) after that learner's first Ascent backup. Then use
report SHA0 SHA1 SHA2 SHA3 on the four captures in order.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from time import perf_counter
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from plan_features import main_menu


ORDINARY = 430
ACTOR = .8
VALUE = .95
ATTEMPT = Path('.neural/cloud-ascent-e1268/attempt-ae94b264b53d441b880c767c16e02c5e')
SELECTION = '33ab158f16065ad7a2f2a3a4615dc41368e97238ef67cf9680fbf4ead366f92b'
LAUNCH = 'f82969f57967407c186b6d6809e428c7f4860f78465589427fd61658aef609a6'
PARENTS = 'a59dc03ca211f1f9cc55009693f67d91a58ba85a52b784296458a5cd644664e9'
MAIN, OWN_OTHER, REACTIVE = range(3)


def destination(slot):
    require(type(slot) is int and 0 <= slot < 4, 'Unknown learner')
    return Path('.neural')/f'opening-credit-e1279-{slot}.npz'


def capture(slot):
    import torch
    import ascent_results as study
    import circuit_panels
    import draw_slope as source
    import list_gradient as actor
    from span_window import _bind

    start = perf_counter()
    torch.set_num_threads(2)
    out = destination(slot).absolute()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and out.parent == Path('.neural').resolve(strict=True) and not os.path.lexists(out),
            'Expected CPU and a new output')
    exe = source.EXE.resolve(strict=True)
    actor.actor.pinned(exe, source.ACTOR)
    field = circuit_panels.study(ascent=True)
    key = field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Expected original scorer')
    attempt = ATTEMPT.absolute()
    require(sha256(regular(attempt/'selection.json').read_bytes()).hexdigest() == SELECTION
            and study.protocol().launch == LAUNCH, 'Wrong Ascent input')
    course, jobs, pairs = _bind(actor.sources, cache=study)(attempt, count=ORDINARY, slots=(slot,))
    require(course.pin == PARENTS and len(pairs) == ORDINARY, 'Changed Reach parents or ordinary deals')
    (name, lane, archive, marker, work, moves, evidence), = jobs
    require((name, lane) == ('ascent-'+'ab'[slot//2], f'lane{slot%2}')
            and json.loads(work)['seed'] == f'{name}-{slot%2}/0/0', 'Wrong learner or draw schedule')
    raw = _bind(actor.parents, cache=study)(course)[name, lane]
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass'
            and state['config'] == dict(width=192, depth=3, mechanics=True), 'Unexpected teacher or model')
    net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
    identity = dict(slot=slot, name=name, lane=lane, archive=archive, marker=marker, scorer=key,
                    parent=sha256(raw).hexdigest(), launch=LAUNCH, actor=source.ACTOR,
                    registration=sha256(json.dumps(pairs, sort_keys=True).encode()).hexdigest())
    print('Verified start', json.dumps(identity, sort_keys=True), flush=True)
    histories = actor.replay(exe, work, moves, evidence, ORDINARY)
    observed = {}

    def remember(history, outcome, behavior):
        require(id(history) not in observed, 'Duplicate seat')
        seq = learning.Sequence(history, outcome, behavior)
        observed[id(history)] = seq
        return seq

    games = actor.capture(model, SimpleNamespace(Sequence=remember, credit=learning.credit),
                          net.eval(), histories, evidence)
    rows, results, lengths, spans = [], [], [], []
    for i, (g, hist) in enumerate(zip(games, histories, strict=True)):
        seq = observed.pop(id(hist))
        headers = np.stack([r[:52] for r in hist])
        live = headers[:, 1] > 1
        values = np.array([x[1] for x in seq.behavior], np.float32)
        win = 1 if evidence[i]['winner'] == 'runner' else -1
        require(seq.result == win and np.array_equal(win-values, g.terminal.numpy())
                and np.array_equal(headers[:, 1], g.lengths.numpy()) and (headers[:, 4] == 1).all()
                and np.array_equal(headers[:, 2], g.chosen.numpy()) and live.any(),
                'Wrong outcome, menu, choice or seat')
        groups = np.where(main_menu(headers[:, 4:]), MAIN, np.where(headers[:, 5] == 1, OWN_OTHER, REACTIVE))
        # No cards, features or forecasts from the other seat survive capture.
        rows.append(np.column_stack((np.flatnonzero(live), headers[live, 6], groups[live],
                                     values[live], seq.advantages[live], seq.returns[live])).astype(np.float32))
        results.append(win)
        lengths.append(int(live.sum()))
        spans.append(len(hist))
    require(len(games) == ORDINARY and not observed and key == field.reference(), 'Changed replay')
    actor.actor.pinned(exe, source.ACTOR)
    payload = dict(identity=json.dumps(identity, sort_keys=True), data=np.concatenate(rows),
                   outcomes=np.asarray(results, np.int8), lengths=np.asarray(lengths, np.int32),
                   spans=np.asarray(spans, np.int32))
    with out.open('xb') as dest:
        np.savez_compressed(dest, **payload)
    print('Saved', slot, sum(spans), sum(lengths), sha256(out.read_bytes()).hexdigest(),
          round(perf_counter()-start, 2), flush=True)



# The six elementary terms partition outgoing voluntary TD increments.
# The remaining summaries are overlapping views of the same increments.
TERMS = ('opening', 'later_main', 'own_other', 'corp_turn', 'next_round', 'two_plus')
ALL_LATER = ('later_main_all', 'own_other_all', 'corp_turn_all')
GROUPS = (*TERMS, *ALL_LATER, 'later_rounds', 'after_opening', 'full')
WIDTHS = (16, 64)
SPANS = ('same', 'adjacent')


def decompose(rows, outcome, span):
    """Assign each change in value to the action just before it.

    The outcome substitutes for the estimate after the final voluntary
    action. The same next-state estimate can also reflect intervening
    draws, prompts and actions by the opponent. This is a credit ledger,
    not a causal attribution to one decision.
    """
    require(rows.ndim == 2 and len(rows) > 0 and rows.shape[1] == 6 and np.isfinite(rows).all()
            and outcome in (-1, 1) and np.array_equal(rows[:, :3], np.floor(rows[:, :3])),
            'Invalid Runner rows')
    position, turn, kind = rows[:, :3].astype(np.int64).T
    v, advantage, target = rows[:, 3:].astype(np.float64).T
    require(0 <= position[0] and position[-1] < span and (np.diff(position) > 0).all()
            and turn[0] >= 0 and (np.diff(turn) >= 0).all() and np.isin(kind, [MAIN, OWN_OTHER, REACTIVE]).all()
            and (np.abs(v) <= 1).all(), 'Invalid seat clock or forecast')
    delta = np.diff(v, append=float(outcome))
    traces = np.empty((len(v)+1, 2))
    traces[-1] = 0.
    decay = np.asarray((ACTOR, VALUE))
    for j in range(len(v)-1, -1, -1):
        traces[j] = delta[j] + decay*traces[j+1]
    require(np.max(np.abs(traces[:-1, 0]-advantage)) < 2e-7
            and np.max(np.abs(traces[:-1, 1]+v-target)) < 2e-7, 'Inconsistent voluntary credit')
    mains = {}
    for j in np.flatnonzero(kind == MAIN).tolist():
        mains.setdefault(int(turn[j]), []).append(j)
    terms, links = [], []
    counts = np.zeros((2, 3), np.int64)
    powers = ACTOR**np.arange(len(v))
    for t, indices in mains.items():
        i, end = indices[0], indices[-1]
        # Full seat indices include every forced observation. Reset block
        # boundaries at seat row zero even if the first main choice is late.
        if i != end:
            for axis, start in enumerate((i, mains.get(t-1, [None])[0])):
                if start is not None:
                    counts[axis] += [1, *(position[start]//w == position[end]//w for w in WIDTHS)]
        if t+1 in mains:
            d = mains[t+1][0]-i
            # The next first-main advantage is a discounted suffix of
            # today's. The intervening pre-main reactions stay in the prefix.
            weight = powers[d]
            links.append((d, weight, weight*traces[i+d, 0], traces[i, 0]))
        later = turn[i:]-t
        group = np.where(later == 0, kind[i:]+1, np.where(later == 1, 4, 5))
        group[0] = 0
        increments = powers[:len(group)]*delta[i:]
        credit = np.bincount(group, weights=increments, minlength=len(TERMS))
        # Corp's next turn can already be in a new round. Keep an orthogonal
        # split by the active player and menu independent of this boundary.
        by_menu = np.bincount(kind[i+1:], weights=increments[1:], minlength=len(ALL_LATER))
        total = traces[i, 0]
        require(abs(credit.sum()-total) < 1e-10, 'Incomplete opening credit')
        require(abs(credit[0]+by_menu.sum()-total) < 1e-10, 'Incomplete action partition')
        terms.append((*credit, *by_menu, credit[4]+credit[5], credit[1:].sum(), total))
    return (np.asarray(terms).reshape(-1, len(GROUPS)), np.asarray(links).reshape(-1, 4), counts)


def reversals(total, part):
    # Only count a change across zero when both margins exceed FP32 noise.
    before = total-part
    return ((before > 2e-7) & (total < -2e-7)) | ((before < -2e-7) & (total > 2e-7))


def totals(rows, outcome, span):
    terms, links, counts = decompose(rows, outcome, span)
    full = terms[:, -1:]
    # A strict reversal excludes ties. A suffix is deleted arithmetically
    # by retaining the boundary forecast at the start of that suffix.
    flips = reversals(full, terms)
    cross = full*terms
    link_flips = reversals(links[:, 3], links[:, 2])
    return np.r_[len(terms), terms.sum(0), np.abs(terms).sum(0), (terms**2).sum(0),
                 cross.sum(0), flips.sum(0), counts.ravel(),
                 len(links), links[:, 0].sum(), links[:, 1].sum(), np.abs(links[:, 2]).sum(),
                 (links[:, 2]*links[:, 3]).sum(), (links[:, 3]**2).sum(), link_flips.sum()]


def estimates(matrix):
    """All ratios pool openings. Resampling preserves all learners on one registration."""
    n = matrix[:, :1]
    end = 1+5*len(GROUPS)
    signed, magnitude, square, cross, flips = np.split(matrix[:, 1:end], 5, axis=1)
    spans = matrix[:, end:end+6].reshape(-1, 2, 3)
    pairs, delay, weight, tail, linked, power, rev = matrix[:, end+6:].T
    require((n > 0).all() and (spans[:, :, 0] > 0).all() and (pairs > 0).all()
            and (square[:, -1] > 0).all() and (power > 0).all(), 'Missing opening or adjacent evidence')
    # Each elementary cross share is signed. Together they sum to one,
    # even if different increments cancel. Individual RMS values do not add.
    values = dict(mean=signed/n, mean_abs=magnitude/n, rms=np.sqrt(square/n),
                  cross_share=cross/square[:, -1:], reversal_rate=flips/n)
    result = {g: {k: v[:, i] for k, v in values.items()} for i, g in enumerate(GROUPS)}
    result['next_main_round'] = dict(delay=delay/pairs, weight=weight/pairs, mean_abs=tail/pairs,
                                     cross_share=linked/power, reversal_rate=rev/pairs)
    for i, group in enumerate(SPANS):
        result[group] = {str(w): spans[:, i, j+1]/spans[:, i, 0] for j, w in enumerate(WIDTHS)}
    return result


def report(matrix, *, draws=4000):
    require(matrix.shape == (4, ORDINARY, 1+5*len(GROUPS)+6+7) and np.isfinite(matrix).all(),
            'Incomplete four-learner capture')
    per_index = matrix.sum(0)
    rng = np.random.default_rng(1279)
    sample = rng.multinomial(ORDINARY, np.full(ORDINARY, 1/ORDINARY), draws)
    counts = per_index.sum(0)
    # A fixed summation order avoids thread-dependent rounding of interval endpoints.
    resampled = np.einsum('ij,jk->ik', sample, per_index, optimize=False)
    packed = np.vstack((counts, matrix.sum(1), resampled))
    def summary(v):
        return dict(estimate=float(v[0]), lanes=v[1:5].tolist(), ci95=np.quantile(v[5:], [.025, .975]).tolist())
    end = 1+5*len(GROUPS)
    return dict(openings=int(counts[0]), spans=counts[end:end+6].astype(int).reshape(2, 3).tolist(),
                adjacent=int(counts[end+6]), reversals=dict(zip(GROUPS, counts[end-len(GROUPS):end].astype(int).tolist())),
                adjacent_reversals=int(counts[-1]), draws=draws, seed=1279,
                scores={k: {metric: summary(v) for metric, v in group.items()}
                        for k, group in estimates(packed).items()})


def score(digests):
    import ascent_results as study
    import draw_slope as source
    attempt = ATTEMPT.absolute()
    require(sha256(regular(attempt/'selection.json').read_bytes()).hexdigest() == SELECTION
            and study.protocol().launch == LAUNCH and len(digests) == 4, 'Wrong Ascent evidence')
    course = study.plan.course(attempt.parent)
    require(course.pin == PARENTS, 'Wrong parents')
    records, matrix = [], []
    for slot, pin in enumerate(digests):
        path = regular(destination(slot).absolute())
        raw = path.read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Changed E1279 capture')
        with np.load(BytesIO(raw), allow_pickle=False) as data:
            record = json.loads(str(data['identity']))
            table, outcomes, lengths, spans = (data[k] for k in ('data', 'outcomes', 'lengths', 'spans'))
        name, lane = 'ascent-'+'ab'[slot//2], f'lane{slot%2}'
        require(record['slot'] == slot and record['name'] == name and record['lane'] == lane
                and record['launch'] == LAUNCH and record['actor'] == source.ACTOR
                and record['parent'] == course.parents[name][lane]['checkpoint']
                and table.dtype == np.float32 and outcomes.dtype == np.int8
                and outcomes.shape == lengths.shape == spans.shape == (ORDINARY,)
                and lengths.dtype == spans.dtype == np.int32 and (lengths > 0).all()
                and lengths.sum() == len(table), 'Mismatched capture or learner')
        records.append(dict(record, sha256=pin, rows=int(spans.sum()), voluntary=len(table)))
        games = np.split(table, lengths.cumsum()[:-1])
        matrix.append(np.stack([totals(*args) for args in zip(games, outcomes, spans, strict=True)]))
    require(all(len({r[k] for r in records}) == 1 for k in ('scorer', 'registration'))
            and all(len({r[k] for r in records}) == 4 for k in ('parent', 'marker')),
            'Mixed registrations, scorers or repeated histories')
    require(records[0]['registration'] == 'e339727a7ebec003367084c805abec3bd5aabb3e50adc6bfbe77be14087d5935',
            'Changed opening registration order')
    return dict(inputs=records, **report(np.stack(matrix)))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(dest='command', required=True)
    commands.add_parser('capture').add_argument('slot', type=int, choices=range(4))
    commands.add_parser('report').add_argument('digests', nargs=4)
    args = cli.parse_args()
    if args.command == 'capture':
        capture(args.slot)
    else:
        print(json.dumps(score(args.digests), allow_nan=False, sort_keys=True))
