"""Does registration still predict self-play outcomes given the frozen opening value?

Run from game/ with Bun, CPU Torch and single-threaded BLAS:
    python -B bench/neural/opening_values.py .neural/linux-e496

The inputs are the two E475 generation-six training seals. Each parent
observes just its own seat at its first decision. Evaluate ordinary control
games only. Never use the opposite seat's learned forecast in a predictor.
"""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import registration_signal as signal
from registration_signal import Game, require, signature
import warm_parents
import warm_plan
import warm_rate
import warm_results as warm
import window_results as window


ARCHIVES = {
    'warm-a': '7b3d0a9e923207eab2ef8ffd70245d12d00bfed24a992edc28e42c3fe6719611',
    'warm-b': '7e7d33225e7cd4c63dacd86c79ba5e7ddb2816512a734ab33d3ca06e9c6b8dca',
}


def packed_rows(raw, games):
    data = np.frombuffer(raw, dtype='<i2')
    at = 0
    for i in range(2*games):
        require(at+5 <= len(data), 'Missing opening')
        b = int(data[at])
        end = at + 4 + 48 + b*33 + 2*36
        require(b > 0 and end <= len(data) and data[at+1:at+5].tolist() == [2, -1, 0, i % 2]
                and np.all(data[end-b:end] == -1), 'Invalid seat, opening shape or label')
        yield data[at:end]
        at = end
    require(at == len(data), 'Unexpected extra opening')


def openings(spec, first):
    require(len(first) == 430 and all(type(i) is int and i in (0, 1) for i in first), 'Invalid Corp mulligans')
    data = json.dumps(dict(spec=spec, corp=first), separators=(',', ':')).encode()
    raw = subprocess.check_output(['bun', HERE/'opening_values.ts'], input=data)
    return list(packed_rows(raw, len(first)))


def parent(seed):
    import model
    import torch
    raw = warm_parents.parent_bytes(seed)
    info = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)
    require(info['metadata']['teacher_free'] is True and info['metadata']['profile'] == warm_rate.PROFILE,
            'Expected teacher-free compact 9')
    net, _ = model.load(io.BytesIO(raw), info['schema'], torch.device('cpu'))
    return net.eval()


def values(net, rows):
    import model
    import torch
    out = []
    with torch.inference_mode():
        for lo in range(0, len(rows), 128):
            batch = rows[lo:lo+128]
            state, boards, actions = model.batch_rows(batch, net.device, net.spec)
            hidden = torch.zeros(len(batch), model.state_width(net), device=net.device)
            _, v, _, _ = net(state, boards, actions, hidden, compute_belief=False)
            out.append(v.numpy().copy())
    estimates = np.concatenate(out).reshape(-1, 2).astype(np.float64)
    require(np.all(np.abs(estimates) <= 1), 'Invalid forecast')
    # Score both on the signed Corp outcome, preserving separate predictors.
    estimates[:, 1] *= -1
    return estimates


def read(folder, job, study):
    name = job['name']
    path = folder/(name+'-gen6.tar.gz')
    files, hashes = window.heads.read_archive(path, job, ARCHIVES[name], extended=True, curve=True)
    manifest = window.window_archive.validate(path, job, terminal=False)
    seed = warm.SEEDS[name][0]
    require(manifest['count'] == 80 and hashes['scratch.pt'] == warm_rate.PARENTS[seed]['checkpoint']
            and files['lane0-workload.json'] == files['lane1-workload.json'], 'Incomplete or changed opening data')
    lane = 'lane'+str(1-warm_plan.TREATMENT[name])
    schedule = files[lane+'-workload.json']
    rounds = window.base.schedule(schedule, name+'-0', warm_plan, study)
    assignment = warm_rate.assignment(seed, lane, sha256(schedule).hexdigest())
    require(assignment['rate'] == warm_rate.BASE, 'Expected the standard rate')
    net = parent(seed)
    games, predictions = [], []
    for i, spec in enumerate(rounds):
        key = f'{lane}/{i:04d}'
        marker = json.loads(files[key+'.ready.json'])
        require(marker['log'][-1]['warm_rate'] == assignment and
                all(marker['files'][s] == hashes[key+s] for s in ('.json', '.choices.json', '.audit.json'))
                and json.loads(files[key+'.json']) == spec, 'Mismatched rate, deal or receipt')
        moves = json.loads(files[key+'.choices.json'])
        checks = json.loads(files[key+'.audit.json'])['checked']
        require(len(moves) == len(checks) == spec['games'] == len(spec['pairs']) == 432, 'Incomplete update')
        rows = openings(spec, [seq[0] for seq in moves[:430]])
        predictions.append(values(net, rows))
        for j, (c, r) in enumerate(spec['pairs'][:430]):
            record = checks[j]
            require(record['deal'] == j and record['winner'] in ('corp', 'runner'), 'Missing winner')
            games.append(Game(signature(c), signature(r), 1 if record['winner'] == 'corp' else -1, i))
    return games, np.concatenate(predictions)


def calibration(train, test, columns, target):
    def design(x):
        return np.column_stack([np.ones(len(x)), x[:, columns]])
    a, b = design(train), design(test)
    require(a.shape[0] == len(target) and np.isfinite(a).all() and np.isfinite(b).all()
            and np.all(np.abs(target) == 1), 'Invalid forecast or target')
    beta = np.linalg.lstsq(a, target, rcond=None)[0]
    return (b @ beta).clip(-1, 1), beta.tolist()


def compare(train, test, deck):
    # Both jobs use the same registrations in the same order. Train the
    # calibration on the opposite parent AND different rotations.
    fit, x = train
    hold, z = test
    require(len(fit) == len(hold) == 40*430 and x.shape == z.shape == (len(fit), 2)
            and all(a[:2] == b[:2] and a.rotation == b.rotation == i//430
                    for i, (a, b) in enumerate(zip(fit, hold, strict=True))), 'Unmatched rotations')
    start = 16*430
    before, after = deck.predict(hold)
    train_y = np.array([g.outcome for g in fit[:start]])
    sample = hold[start:]
    def score(left, right):
        result = signal.score(sample, left, right)
        result['before'] = result.pop('identity')
        result['after'] = result.pop('cards')
        return result
    summary = {}
    for i, seat in enumerate(('corp', 'runner')):
        source = np.column_stack((x[:start, i], before[:start], after[:start]))
        query = np.column_stack((z[start:, i], before[start:], after[start:]))
        predicted, slopes = {}, {}
        for label, cols in [('value', [0]), ('identity', [0, 1]), ('cards', [0, 1, 2])]:
            predicted[label], slopes[label] = calibration(source, query, cols, train_y)
        v, ids, cards = (predicted[k] for k in ('value', 'identity', 'cards'))
        summary[seat] = dict(raw_vs_calibrated=score(query[:, 0], v),
                             plus_identity=score(v, ids),
                             plus_cards=score(ids, cards),
                             all_registration=score(v, cards),
                             coefficients=slopes)
    return dict(registered_only=score(before[start:], after[start:]), seats=summary)


def report(folder):
    import torch
    import window_plan
    torch.set_num_threads(1)
    # Recreate E500 using the same earlier training archive and rotations.
    spec = window.protocol()
    source, (job, _) = signal.inputs(Path('.neural'), spec, signal.pairing.ARCHIVES)
    rows = sum(signal.samples(source, job, spec, window_plan, signal.pairing.ARCHIVES, range(16)), [])
    deck = signal.fit(rows)
    require(sha256(signal.encode(deck.ratings[0], sort=True)).hexdigest() == signal.pairing.RATINGS_SHA,
            'Changed E492 fit')
    study = warm.protocol()
    jobs, _ = window.heads.plan(warm_plan.TARGET, study=study)
    a, b = [read(folder, job, study) for job in jobs]
    return dict(archives=ARCHIVES, warm_a=compare(b, a, deck), warm_b=compare(a, b, deck))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('snapshots', type=Path)
    print(json.dumps(report(parser.parse_args().snapshots), allow_nan=False, indent=2))
