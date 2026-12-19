"""E351 offline Runner target calibration on accepted E286 Scratch training games.

Run from game/ with --archive PATH/paired-a.tar.gz --exe EXE --runtime BUN
--out EMPTY_DIRECTORY. Uses only training tapes and pre-update models from the
pinned terminal receipt. Reconstructed CPU FP32 forecasts differ from the
original BF16 collection. This is neither a PPO update nor a playing test.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import tarfile
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
ARCHIVE = '5cd730c0b415bef3fc8a61635c6ef1695b822b9def208aa1f138feb92c4f9add'
ROUNDS = (0, 8, 15)
GAMES = 432


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def extract(archive, out):
    """Verify the entire receipt before allowing any model load."""
    pins = {}
    selected = {'scratch.pt', 'control/args.json', 'experiment.json'}
    for i in ROUNDS:
        selected.update(f'control/{i:04d}'+k for k in ('.json', '.choices.json', '.audit.json', '.ready.json'))
        if i:
            selected.update(f'control/{i-1:04d}'+k for k in ('.pt', '.ready.json'))
    with archive.open('rb') as raw:
        require(hashlib.file_digest(raw, 'sha256').hexdigest() == ARCHIVE, 'Changed E286 archive')
        raw.seek(0)
        (out/'control').mkdir(parents=True)
        with tarfile.open(fileobj=raw, mode='r|gz') as tar:
            for member in tar:
                key = member.name.removeprefix('.neural/paired-a/')
                if key not in selected:
                    continue
                require(member.isfile() and key not in pins and 0 < member.size <= 64 << 20,
                        'Invalid training archive member')
                with tar.extractfile(member) as body, (out/key).open('xb') as f:
                    data = body.read()
                    f.write(data)
                pins[key] = hashlib.sha256(data).hexdigest()
    require(pins.keys() == selected and read(out/'experiment.json')['transferred']['scratch'] == pins['scratch.pt']
            and read(out/'control/args.json')['profile'] == 'manual-compact-9-pass', 'Wrong Scratch source')
    for i in ROUNDS:
        key = f'control/{i:04d}'
        receipt = read(out/(key+'.ready.json'))
        require(receipt['identity']['initial'] == pins['scratch.pt']
                and all(receipt['files'][s] == pins[key+s] for s in ('.json', '.choices.json', '.audit.json')),
                'Wrong rollout or audit')
        if i:
            prev = f'control/{i-1:04d}'
            require(read(out/(prev+'.ready.json'))['files']['.pt'] == pins[prev+'.pt'], 'Wrong pre-update model')
    return pins


def collect(out, exe, schema, i):
    from learning import Sequence, credit
    from model import load
    from native_replay import replay
    from seat_grad import reconstruct

    path = out/'control'/f'{i:04d}.json'
    weights = out/'control'/f'{i-1:04d}.pt' if i else out/'scratch.pt'
    model, ck = load(weights, schema, 'cpu')
    model.eval()
    require(ck['metadata']['teacher_free'] is True
            and (not i or ck['step'] == 2*i and ck['metadata']['games'] == i*GAMES), 'Wrong ancestry or step')
    spec, audit, choices, marker = (read(path.with_suffix(s)) for s in
                                    ('.json', '.audit.json', '.choices.json', '.ready.json'))
    update, = [r for r in marker['log'] if 'iteration' in r]
    require(update['teacher_free'] is True and update['paired_actor']['mode'] == 'control'
            and spec['seed'] == f'paired-a/{i}/0' and spec['games'] == GAMES
            and spec['current_links'] and spec['forced_passes'], 'Wrong study arm or round')
    events, inputs = [[] for _ in choices], [[] for _ in choices]

    def observe(batch):
        for item in batch:
            d = item['i']
            row = np.frombuffer(item['row'], dtype='<i2')
            if row[4] == 1:
                x = row.copy()
                x[2] = choices[d][len(events[d])]
                inputs[d].append(x)
            events[d].append((int(row[4]), int(row[1])))

    info = replay(path, exe, observe=observe)
    require(info['complete'] == GAMES and sum(map(len, inputs)) == update['paired_actor']['runner']['rows']
            and sum(n > 1 for game in events for _, n in game) == update['decisions'], 'Incomplete replay')
    start = perf_counter()
    with (out/f'{i}.jsonl').open('x', encoding='ascii') as f:
        for d, rows in enumerate(inputs):
            z = 1 if audit['checked'][d]['winner'] == 'runner' else -1
            rows[-1][3] = z
            seq = Sequence(rows, z)
            reconstruct(model, seq, 16)
            control, advantage = seq.returns, seq.advantages
            credit(seq, .8, .98)
            require(np.array_equal(advantage, seq.advantages), 'Changed actor advantage')
            result = dict(i=d, events=events[d], values=[r[1] for r in seq.behavior],
                          result=z, control=control.tolist(), long=seq.returns.tolist())
            print(json.dumps(result, allow_nan=False, separators=(',', ':')), file=f)
            inputs[d] = None
    return dict(info, reconstruction_s=perf_counter()-start)


def measure(game):
    """One contribution per game, including singleton rows in the value loss."""
    s, menu = np.asarray(game['events']).T
    z = game['result']
    v, a, b = (np.asarray(game[key], dtype=float) for key in ('values', 'control', 'long'))
    require(z in (-1, 1) and np.isin(s, [0, 1]).all() and (menu > 0).all()
            and a.shape == b.shape == v.shape == (int(s.sum()),) and v.size and (abs(v) <= 1).all(),
            'Invalid seat history')
    active = menu > 1
    ticks = np.stack([(s == side) & active for side in (0, 1)], axis=1)
    counts = ticks.sum(0)
    require(counts.min() > 0, 'Expected decisions for both seats')
    # E337 compares terminal coefficients at common game instants. Exclude
    # the current action when counting future voluntary decisions.
    c, r = (counts - ticks.cumsum(0))[active].T
    mismatch = [np.mean(abs(.95**c - lam**r)) for lam in (.95, .98)]
    row = dict(corp=counts[0], runner=counts[1], rows=v.size, remaining_c=c.mean(),
               remaining_r=r.mean(), gap95=mismatch[0], gap98=mismatch[1],
               gap_change=mismatch[1]-mismatch[0], improved=float(mismatch[1] < mismatch[0]))
    move = active[s == 1]
    for label, target, lam in (('95', a, .95), ('98', b, .98)):
        # Check the exact target independently of learning.credit.
        value = z
        expected = np.empty(v.size, dtype=np.float32)
        for j in reversed(range(v.size)):
            expected[j] = value
            if move[j]:
                value = v[j] + lam * (value-v[j])
        require(np.array_equal(expected, target), 'Wrong reward or decision clock')
        residual = target-v
        # d squared-error / d pre-tanh, omitting the shared factor of two.
        grad = residual*(1-v*v)
        row['mse'+label] = np.mean(residual**2)
        row['energy'+label] = np.mean(grad**2)
        row['abs'+label] = np.mean(abs(grad))
        row['bias_energy'+label] = np.mean(grad)**2
        row['pooled_energy'+label] = np.sum(grad**2)
    row['sign_flip'] = np.mean((a-v)*(b-v) < 0)
    return row


def describe(means, weight):
    """Accept column means (scalars or bootstrap samples) with equal game weights."""
    def ratio(field):
        return means[field+'98'] / means[field+'95']

    rms = np.sqrt(ratio('energy'))
    return dict(runner_per_corp=means['runner']/means['corp'],
                matched_lambda=.95**(means['remaining_c']/means['remaining_r']),
                **{key: means[key] for key in ('gap95', 'gap98', 'gap_change', 'improved', 'mse95',
                                               'mse98', 'sign_flip', 'energy95', 'energy98')},
                rms_ratio=rms, weight=1/rms, pooled_weight=1/np.sqrt(ratio('pooled_energy')),
                scaled_pooled_rms_ratio=weight*np.sqrt(ratio('pooled_energy')),
                scaled_rms_ratio=weight*rms, scaled_mean_abs_ratio=weight*ratio('abs'),
                scaled_bias_rms_ratio=weight*np.sqrt(ratio('bias_energy')),
                scaled_mse_ratio=weight*ratio('mse'))


def report(blocks):
    # Resample whole games within each fixed training update, with both arms
    # paired. The three policies are successive checkpoints of the same seed.
    rng = np.random.default_rng(351)
    columns = tuple(next(iter(blocks.values()))[0])
    matrices = {k: np.array([[row[c] for c in columns] for row in rows]) for k, rows in blocks.items()}
    require(all(len(m) == GAMES and np.isfinite(m).all() for m in matrices.values()), 'Incomplete game data')
    def columns_of(x):
        return dict(zip(columns, x.T, strict=True))

    pooled = np.concatenate(list(matrices.values()))
    weight = round(float(describe(columns_of(pooled.mean(0)), 1.)['weight']), 2)
    summaries, draws = {}, []
    for k, m in [*matrices.items(), ('all', pooled)]:
        if k != 'all':
            draws.append(rng.multinomial(GAMES, np.full(GAMES, 1/GAMES), 5000) @ m / GAMES)
        boot = draws[-1] if k != 'all' else np.mean(draws, axis=0)
        sample = describe(columns_of(boot), weight)
        estimates = describe(columns_of(m.mean(0)), weight)
        totals = columns_of(m.sum(0))
        summaries[k] = dict(games=len(m), **{c: int(totals[c]) for c in ('corp', 'runner', 'rows')},
                            estimates={key: [float(x), *np.percentile(sample[key], [2.5, 97.5]).tolist()]
                                       for key, x in estimates.items()})
    return dict(weight=weight, blocks=summaries, draws=5000, seed=351,
                note='Point, paired 95% interval conditional on fixed training blocks. '
                     'Scale held fixed for post-adjustment diagnostics. Output derivatives only.')


def summarize(folder):
    blocks = {}
    for i in ROUNDS:
        rows = []
        with (folder/f'{i}.jsonl').open() as f:
            for d, line in enumerate(f):
                game = json.loads(line)
                require(game['i'] == d, 'Changed deal order')
                rows.append(measure(game))
        blocks[str(i)] = rows
    return report(blocks)


def time_credit(folder):
    """Time only learning.credit on the Runner forecasts, without the PPO loss."""
    from learning import Sequence, credit

    seats = []
    for i in ROUNDS:
        with (folder/f'{i}.jsonl').open() as f:
            for line in f:
                row = json.loads(line)
                # Only the menu size and old value are read by ordinary GAE.
                sizes = [np.array([0, n], dtype=np.int16) for seat, n in row['events'] if seat]
                seq = Sequence(sizes, row['result'], [(None, v, None) for v in row['values']])
                for lam, key in ((.95, 'control'), (.98, 'long')):
                    credit(seq, .8, lam)
                    require(np.array_equal(seq.returns, row[key]), 'Inconsistent cached return')
                seats.append(seq)

    def run(lam):
        start = perf_counter()
        for seq in seats:
            credit(seq, .8, lam)
        return perf_counter()-start

    run(.95)
    run(.98)
    elapsed = np.array([[run(.98), run(.95)][::-1] if j % 2 else [run(.95), run(.98)] for j in range(10)])
    return dict(games=len(seats), seconds=elapsed.tolist(), median_s=np.median(elapsed, axis=0).tolist(),
                total_ratio=elapsed[:, 1].sum()/elapsed[:, 0].sum())


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--runtime', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='2')
    import torch
    from native import manual_schema

    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    pins = extract(args.archive, args.out)
    schema = manual_schema(str(args.runtime), True, True, True, True, True, False, True, True)
    timing = {}
    for i in ROUNDS:
        timing[i] = collect(args.out, args.exe, schema, i)
        print(json.dumps(timing[i]), flush=True)
    result = dict(summarize(args.out), archive=ARCHIVE, pins=pins, replay=timing, torch=torch.__version__,
                  exe=digest(args.exe), runtime=digest(args.runtime), credit_timing=time_credit(args.out))
    (args.out/'result.json').write_text(json.dumps(result, indent=2, allow_nan=False))
    print(json.dumps(result['blocks']['all'], allow_nan=False))


if __name__ == '__main__':
    main()
