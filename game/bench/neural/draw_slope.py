"""E1168. Score a confidence-dependent tilt of random draws on the four E1148 starts.

From the operator game directory with CUDA hidden, run draw_slope.py capture
--out .neural/draw-e1168.npz, then draw_slope.py report CAPTURE SHA256.
Deal indices 1 and 2 modulo 3 form the primary estimate. Use --check for
the held multiple-of-three indices. This never samples a new game.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import random
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from dual_report import require
import sustain_results as study
from span_window import _bind


EXE = HERE.parent/'rust/target/release/trace7-sim.exe'
ACTOR = '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737'
ATTEMPT = study.plan.TARGET/'attempt-09035fdda6d7497986ba8fd92eb33604'
SELECTION = '01c037295359be17a669f581b108523c6a646b8659490bad277cabbfc5330369'
LAUNCH = 'b5fce631bb810e76dcbc350856ed1ba0affb67d6640dfc4c784ad56488b557b6'
ORIGINS = 'e8d45d4333b7e5c4a056025a2c750b59e92438d46710bc76a189ddbf0e7073fe'
BITS, ORDINARY = 24, 430
COLUMNS = ('decisions', 'mismatch', 'variable', 'variance', 'draw', 'square', 'terminal', 'gae')
COUNT, MISS, VARIABLE, MASS, SCORE, SQUARE, END, ADV = range(len(COLUMNS))
DESIGN = dict(study='E1168', launch=LAUNCH, origins=ORIGINS, selection=SELECTION, actor=ACTOR,
              cutoff=.9, bits=BITS, seat='runner', split=3, update=0, ordinary=ORDINARY, columns=list(COLUMNS),
              primary='terminal slope on pmax >= .9 minus terminal slope on pmax < .9')


def draws(seed, deal, i, n):
    """The frozen arena takes one draw per encoded row, including singleton observations."""
    rng = random.Random(json.dumps([seed, deal, i, 'runner']))
    return np.fromiter((rng.getrandbits(BITS) for _ in range(n)), np.int64, count=n)


def instrument(logits, lengths, u):
    """Apply a centered score to the pre-action draw, without using the logged action.

    Use the frozen CPU logits to define our own discrete partition of the 24-bit
    random numbers. We do not know the GPU's exact BF16 probabilities. Center by
    this partition's actual integer masses, even when FP32 and BF16 disagree.
    """
    n, scale = len(lengths), 1 << BITS
    require(n and lengths.shape == u.shape == (n,) and lengths.dtype.kind in 'iu' and (lengths > 0).all()
            and logits.shape == (lengths.sum(),) and np.isfinite(logits).all()
            and u.dtype.kind in 'iu' and ((u >= 0) & (u < scale)).all(), 'Invalid Runner draw or menu')
    legal = np.arange(int(lengths.max()))[None, :] < lengths[:, None]
    z = np.full(legal.shape, -np.inf)
    z[legal] = logits
    z -= z.max(axis=1, keepdims=True)
    cdf = np.exp(z).cumsum(axis=1)
    pmax = 1. / cdf[:, -1].copy()
    cdf /= cdf[:, -1:].copy()
    # For integer u, u / 2**24 < cdf iff u < ceil(cdf * 2**24).
    edge = np.ceil(cdf * scale).astype(np.int64)
    chosen = (edge <= u[:, None]).sum(axis=1)
    mass = np.diff(edge, axis=1, prepend=0) / scale
    require((chosen < lengths).all() and (mass >= 0).all() and (mass.sum(axis=1) == 1).all(),
            'Invalid draw partition')
    z[~legal] = 0.
    z -= (z*mass).sum(axis=1, keepdims=True)
    return chosen, z[np.arange(n), chosen], (z*z*mass).sum(axis=1), pmax


def measure(game, seed, deal, i):
    lengths, chosen, logits, terminal, gae = (
        x.detach().cpu().numpy() for x in (game.lengths, game.chosen, game.logits, game.terminal, game.gae))
    require(all(x.shape == lengths.shape for x in (chosen, terminal, gae))
            and chosen.dtype.kind in 'iu' and ((chosen >= 0) & (chosen < lengths)).all()
            and np.isfinite(terminal).all() and np.isfinite(gae).all(), 'Invalid outcome or selection')
    action, d, var, pmax = instrument(logits, lengths, draws(seed, deal, i, len(lengths)))
    live = lengths > 1
    high = pmax >= DESIGN['cutoff']
    rows = np.column_stack((np.ones(len(d)), action != chosen, var > 0, var, d, d*d, d*terminal, d*gae))
    return np.stack([rows[live & mask].sum(0) for mask in (~high, high)])


def inputs():
    from checkpoint_window import regular
    import list_gradient as source
    path = ATTEMPT.absolute()
    require(sha256(regular(path/'selection.json').read_bytes()).hexdigest() == SELECTION
            and study.protocol().launch == LAUNCH and source.ORDINARY == ORDINARY, 'Wrong Sustain selection')
    course, jobs, pairs = _bind(source.sources, cache=study)(path)
    require(course.pin == ORIGINS and len(pairs) == ORDINARY and len(jobs) == 4, 'Wrong Sustain starts')
    return course, jobs, sha256(json.dumps(pairs, sort_keys=True).encode()).hexdigest()


def metadata(course, jobs):
    records = []
    order = [(name, lane) for name in study.SEEDS for lane in study.LANES]
    for (name, lane, archive, marker, work, _, _), key in zip(jobs, order, strict=True):
        slot = study.LANES.index(lane)
        deal = json.loads(work)['seed']
        require((name, lane) == key and deal == f'{name}-{slot}/0/0', 'Unexpected input order or draw seed')
        parent = course.parents[key[0]][key[1]]
        records.append(dict(job=name, lane=lane, marker=marker, archive=archive, deal=deal,
                            seed=study.SEEDS[name][slot], parent=parent['checkpoint'], rate=parent['rate']))
    return records


def capture(out):
    import torch
    import list_gradient as source
    import circuit_panels
    out = out.absolute()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and out.parent == Path('.neural').resolve(strict=True)
            and not os.path.lexists(out) and out.suffix == '.npz', 'Use CPU and a new operator capture')
    torch.set_num_threads(5)
    exe = EXE.resolve(strict=True)
    source.actor.pinned(exe, ACTOR)
    field = circuit_panels.study(sustain=True)
    key = field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Expected frozen scorer')
    course, jobs, registration = inputs()
    records = metadata(course, jobs)
    raw = _bind(source.parents, cache=study)(course)
    totals = []
    for record, (name, lane, _, _, work, moves, evidence) in zip(records, jobs, strict=True):
        data = raw[name, lane]
        state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass'
                and state['config'] == dict(width=192, depth=3, mechanics=True), 'Wrong policy')
        net, _ = model.load(BytesIO(data), state['schema'], torch.device('cpu'))
        histories = source.replay(exe, work, moves, evidence, ORDINARY)
        games = source.capture(model, learning, net.eval(), histories, evidence)
        rows = np.stack([measure(g, record['seed'], record['deal'], i) for i, g in enumerate(games)])
        count, missed = rows[..., [COUNT, MISS]].sum(axis=(0, 1))
        require(count == sum(int((g.lengths > 1).sum()) for g in games) and missed < count*.05,
                'Misaligned policy draws')
        print(name, lane, 'decisions', int(count), 'mismatches', int(missed), flush=True)
        totals.append(rows)
        del games, histories, net, state
    source.actor.pinned(exe, ACTOR)
    require(key == field.reference(), 'Changed scorer')
    validate(records, registration, np.stack(totals))
    with out.open('xb') as dest:
        np.savez_compressed(dest, design=json.dumps(DESIGN), registration=registration,
                            records=json.dumps(records), scores=np.stack(totals))
    print('sha256', sha256(out.read_bytes()).hexdigest(), flush=True)


# These are invariant after the first publication. Later rolling archive hashes
# may change, so do not require an obsolete generation for readback.
PAIRS = '70b82fd2dbe1d67d1c5781b0d4a9a83f5bd4de8e09573efbbf8cbedbd19db9e2'
MARKERS = (
    'dc2077f4e1d78ed8302391b4e363427c840939b88db601cf0f82aaf549f2c746',
    '9857482b7cc7c560567eced986dbb5cd49392e5b4ee7cd09f800d0b9fd22e90e',
    '5f741f982fdb45c15369216b750812514d4a849b97988c7bd2502c42d46ca79a',
    '6d441954cc73c3557446c19f257e8cdb393e4bc8c089a12c65ef9ee119b3331c',
)
PARENTS = (
    'ea9680d68b2f2a4766b7099f0b569a09495c5c77c6ad284d7616bea6d507ba09',
    '33b2b49e43b7b68de84866ac548f21747d21909c689b9cefead56c978f70797b',
    'a8df47652143762531f2590898c74fca117a44edd4c26f6896f8f7b67076c5eb',
    '65c72d7a8ec0105c025a2c70da6c92b03cbed9f4c46b8621432540d2ac867160',
)
GROUPS = dict(all=[0, 1, 2, 3], A=[0, 1], B=[2, 3], lower=[0, 3], higher=[1, 2])


def validate(records, registration, scores):
    require(registration == PAIRS and len(records) == 4 and scores.shape == (4, ORDINARY, 2, len(COLUMNS))
            and scores.dtype == np.float64 and np.isfinite(scores).all(), 'Changed E1168 cohort')
    for i, row in enumerate(records):
        name = ('sustain-a', 'sustain-b')[i//2]
        slot = i % 2
        archive = row['archive']
        require(len(archive) == 64 and all(c in '0123456789abcdef' for c in archive)
                and archive == records[i-slot]['archive']
                and row == dict(job=name, lane='lane'+str(slot), archive=archive, parent=PARENTS[i],
                                seed=(1637, 1657, 1663, 1667)[i], deal=f'{name}-{slot}/0/0', marker=MARKERS[i],
                                rate=3e-6 if i in GROUPS['lower'] else 6e-6), 'Changed E1168 policy or draw stream')
    n, miss, varying, mass, score, square, end, adv = np.moveaxis(scores, -1, 0)
    require((scores[..., :3] == np.floor(scores[..., :3])).all() and (scores[..., :4] >= 0).all()
            and (miss <= n).all() and (varying <= n).all() and (n.sum(2) > 0).all()
            and (miss.sum((1, 2)) < .05*n.sum((1, 2))).all()
            and ((varying > 0) == (mass > 0)).all() and (square >= 0).all()
            and (score**2 <= n*square+1e-8).all() and (end**2 <= 4*n*square+1e-8).all()
            and (adv**2 <= 4*n*square+1e-8).all(), 'Invalid E1168 draw statistics')


def read(path, pin, verify=False):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Wrong draw capture digest')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(json.loads(str(data['design'])) == DESIGN, 'Changed E1168 design')
        records = json.loads(str(data['records']))
        scores = data['scores']
        validate(records, str(data['registration']), scores)
    if verify:
        course, jobs, digest = inputs()
        require(digest == PAIRS and all(row == dict(current, archive=row['archive']) for row, current
                                       in zip(records, metadata(course, jobs), strict=True)),
                'Round zero changed since capture')
    return scores


def interval(values):
    lo, hi = np.quantile(values[1:], [.025, .975])
    return dict(estimate=float(values[0]), ci95=[float(lo), float(hi)])


def slopes(values, weights):
    """Sum within each registration first. Use identical resamples for both strata and targets."""
    n = len(values)
    require(values.shape == (n, 2, len(COLUMNS)) and weights.shape[1] == n and (weights[0] == 1).all(),
            'Unpaired registrations')
    pooled = (weights @ values.reshape(n, -1)).reshape(-1, 2, len(COLUMNS))
    require((pooled[..., MASS] > 0).all(), 'No score variation in a stratum')
    result = {}
    for j, label in enumerate(('less_confident', 'more_confident')):
        row = pooled[0, j]
        result[label] = dict(decisions=int(row[COUNT]), mismatches=int(row[MISS]), variable=int(row[VARIABLE]),
                             variance=float(row[MASS]), mean_score=float(row[SCORE]/row[COUNT]),
                             observed_over_expected_square=float(row[SQUARE]/row[MASS]))
    difference = {}
    for index, label in ((END, 'terminal'), (ADV, 'gae')):
        slope = pooled[:, :, index]/pooled[:, :, MASS]
        result['less_confident'][label] = interval(slope[:, 0])
        result['more_confident'][label] = interval(slope[:, 1])
        difference[label] = interval(slope[:, 1]-slope[:, 0])
    return dict(result, difference=difference)


def summarize(scores, check=False):
    ids = np.flatnonzero((np.arange(ORDINARY) % DESIGN['split'] == 0) == check)
    n = len(ids)
    draws = np.random.default_rng(1168).multinomial(n, np.full(n, 1/n), size=4000)
    weights = np.vstack([np.ones(n), draws])
    groups = {name: slopes(scores[lanes][:, ids].sum(0), weights) for name, lanes in GROUPS.items()}
    return dict(primary=DESIGN['primary'], subset='independent' if check else 'first',
                registrations=n, games=4*n, groups=groups)


def report(path, pin, check, verify):
    return dict(summarize(read(path, pin, verify), check), capture=pin)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    actions = cli.add_subparsers(dest='action', required=True)
    play = actions.add_parser('capture')
    play.add_argument('--out', type=Path, required=True)
    read = actions.add_parser('report')
    read.add_argument('path', type=Path)
    read.add_argument('sha256')
    read.add_argument('--check', action='store_true')
    read.add_argument('--verify', action='store_true', help='Recheck immutable markers on the current publications')
    args = cli.parse_args()
    if args.action == 'capture':
        capture(args.out)
    else:
        print(json.dumps(report(args.path, args.sha256, args.check, args.verify), allow_nan=False, sort_keys=True))
