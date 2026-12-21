"""E1157. Measure E1154's local effect before training a new policy.

Use the first common rollout of each E1115 job, never any subsequent
learned behavior. No CUDA, new deals or checkpoint output. Recompute
the policy and credit in FP32. Keep the exact verified action sequences.
Run from the operator game directory with the E1134 Python environment.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_age_transfer as step
import matchup_forward as frozen
from checkpoint_window import digest, regular
from dual_report import require

seat = step.seat
base = seat.base
EXE = Path('.neural/actor-e1054.exe')
WINDOWS = '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980'
SAMPLE = tuple(range(0, 430, 3))


def inputs(device, learning, model):
    weights, doc = frozen.design()
    plan, path = frozen.age.plan, frozen.ATTEMPT
    _, course, _ = plan._sealed(plan.TARGET)
    job = plan.jobs()[device]
    name = job['name']
    parent = course.parents[name]
    require(name == ('age-a', 'age-b')[device] and digest(regular(EXE)) == WINDOWS, 'Unexpected actor')
    pairs = [[doc['decks'][c], doc['decks'][r]] for c, r in doc['registrations'][0]]
    files, window, _ = frozen.published_window.read(path, job)
    require(window['count'] >= 2, 'Both first steps are required')
    evidence = [frozen.row(files, window, name, device, lane, 0, pairs) for lane in range(2)]
    stems = [f'lane{i}/0000' for i in (0, 1)]
    markers = [json.loads(files[k+'.ready.json']) for k in stems]
    require(evidence[0] == evidence[1] and
            all(markers[0]['age'][k] == markers[1]['age'][k] for k in
                ('rollout_sha256', 'behavior_sha256', 'before', 'counts', 'corp')), 'Mismatched first rollout')
    tasks = [base.drift.curve_replay._task(EXE, name, k, files) for k in stems]
    require(tasks[0][2:4] == tasks[1][2:4]
            and json.loads(tasks[0][4])['checked'] == json.loads(tasks[1][4])['checked'], 'Unmatched replay')
    with patch.object(base.drift, 'EXE', EXE):
        full = base.fresh(files, name, 'lane0', learning, 430, iteration=0)
    require([sum(row[1] > 1 for row in s.rows) for s in full[1::2]] == evidence[0][1][:430],
            'Runner decisions disagree with training')
    seqs = [full[2*i+s] for i in SAMPLE for s in range(2)]
    del full, files
    with tarfile.open(plan.TARGET/'inputs.tar.gz', mode='r|gz') as tar:
        member = next(m for m in tar if m.name == f'.neural/study/{name}/parent.pt')
        require(member.isfile() and 0 < member.size < 64 << 20, 'Missing parent')
        raw = tar.extractfile(member).read()
    require(sha256(raw).hexdigest() == parent['checkpoint'], 'Changed E1115 parent')
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass',
            'Expected teacher-free policy')
    net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
    opt = state['optimizer']
    group, = opt['param_groups']
    require(group['lr'] == 3e-6 and len(opt['state']) == 100 and group['betas'] == (.9, .999)
            and all(int(s['step']) == parent['adam_steps'] for s in opt['state'].values()), 'Changed optimizer')
    group.update(fused=False, foreach=False)
    net.eval()
    for first in range(0, len(seqs), 16):
        group = seqs[first:first+16]
        base.reconstruct(net, [s.rows for s in group], model, group, None, old=False)
    for seq in seqs:
        learning.credit(seq, .8, .95)
    return net, opt, seqs, weights[0, list(SAMPLE)], [pairs[k] for k in SAMPLE], dict(
        job=name, parent=parent['checkpoint'], adam_steps=parent['adam_steps'],
        rollout=markers[0]['age']['rollout_sha256'], design=frozen.PIN)


def map_rows(batches, mapping):
    rows = {}
    for batch in batches:
        for seq, first in batch:
            if seq.rows[0][4] == 1:
                for i, row in enumerate(seq.rows[first:first+16], first):
                    if row[1] > 1:
                        key = id(seq), i
                        require(key not in rows and 0.5 <= mapping[id(seq)] <= 1.5, 'Changed Runner exposure')
                        rows[key] = float(mapping[id(seq)])
    require(rows, 'No voluntary Runner choices')
    return rows


def fit(net, opt, learning, seqs, indices, weights, batches, rng):
    game = [id(seqs[2*i+1]) for i in indices]
    weight = weights[indices]
    require(len(set(game)) == len(indices), 'Repeated fit game')
    steps, changes = {}, {}
    for arm, w in [('ordinary', np.ones_like(weight)), ('weighted', weight), ('shuffle', rng.permutation(weight))]:
        rows = map_rows(batches, dict(zip(game, w, strict=True)))
        sample = batches if arm == 'ordinary' else step.reweight(batches, rows)
        delta, stats = step.trajectory.trajectory(net, opt, learning, sample, 1.)
        changes[arm] = delta
        a = np.array(list(rows.values()))
        steps[arm] = dict(**stats, cosine=base.cosine(changes['ordinary'], delta),
                          decisions=len(a), mean_weight=float(a.mean()), rms=float(np.sqrt((a*a).mean())))
    return changes, steps


def run(device):
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    field = base.drift.circuit_panels.study(relay=True)
    field.reference()
    root = (field.source/base.drift.circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Expected frozen learning modules')
    net, state, seqs, weights, pairs, meta = inputs(device, learning, model)
    halves = seat.partition(pairs)
    require(sorted(halves[0]+halves[1]) == list(range(len(SAMPLE))), 'Incomplete split')
    rng = np.random.default_rng(1157+device)
    print(json.dumps(meta), flush=True)
    for fold, indices in enumerate(halves):
        train = [seqs[2*i+s] for i in indices for s in range(2)]
        batches = list(learning.batches(train, 16, 1024, rng, bucket=True))[:12]
        require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short fit')
        changes, stats = fit(net, state, learning, seqs, indices, weights, batches,
                             np.random.default_rng(11570+device*2+fold))
        print(json.dumps(dict(fold=fold, games=len(indices), fit=stats), allow_nan=False), flush=True)
        for actor, role in enumerate(('corp', 'runner')):
            pool = [seqs[2*i+actor] for i in halves[1-fold]]
            held = list(learning.batches(pool, 16, 1024, rng, bucket=True))[:10]
            require(held and all(seq.rows[0][4] == actor for seq in pool), 'Missing held seat')
            values = step.evaluate(net, learning, held, changes, arms=('weighted', 'shuffle'))
            print(json.dumps(dict(fold=fold, role=role, **values), allow_nan=False), flush=True)


def aggregate(records):
    """Pool within seat by held choices. The two folds share a single parent."""
    output = {role: [] for role in ('corp', 'runner')}
    fits = []
    for device, lines in enumerate(records):
        name = ('age-a', 'age-b')[device]
        first, *rows = lines
        require(first['job'] == name and first['design'] == frozen.PIN and first['parent'] == (
            'cfd03d6051d967bf1295de771451abbeb4cadf006c5f21e38e60531b2426c442',
            'e140970acc91e7e1395b43edc1701eb02360340f9ba6710ef28693f621c055d5')[device]
            and first['adam_steps'] == (715162, 706976)[device] and len(rows) == 6,
            'Incomplete or changed source')
        for fold in range(2):
            training, corp, runner = rows[3*fold:3*fold+3]
            require(training['fold'] == fold and training['games'] > 0 and
                    set(training['fit']) == {'ordinary', 'weighted', 'shuffle'}
                    and len({s['decisions'] for s in training['fit'].values()}) == 1
                    and all(s['steps'] == 12 for s in training['fit'].values()), 'Changed training sample')
            fits.append(training)
            for seat_name, row in (('corp', corp), ('runner', runner)):
                require(row['role'] == seat_name and row['fold'] == fold and 0 < row['games'] <= len(SAMPLE)
                        and row['rows'] >= row['games'] and all(
                            abs(row[arm]['matched']['kl_ratio']-1) <= .001 for arm in ('weighted', 'shuffle')),
                        'Mismatched or unpaired held scores')
                output[seat_name].append(row)
        require(sum(r['games'] for r in fits[-2:]) == len(SAMPLE), 'Missing registration group')
    require(len(fits) == 4, 'Expected both original learners')
    result = dict(steps=144, clipped=sum(s['clipped'] for f in fits for s in f['fit'].values()))
    for role, rows in output.items():
        n = np.array([r['rows'] for r in rows])
        base_scores = np.array([r['ordinary']['choices_micro'][:2] for r in rows])
        section = result[role] = dict(decisions=int(n.sum()))
        for arm in ('weighted', 'shuffle'):
            for variant in ('raw', 'matched'):
                scores = np.array([r[arm][variant]['choices_micro'][:2] for r in rows])
                delta = scores-base_scores
                require(delta.shape == (4, 2) and np.isfinite(delta).all(), 'Invalid alignment')
                section[arm+'_'+variant] = dict(change=np.average(delta, axis=0, weights=n).tolist(),
                                               by_split=delta.tolist())
    return result


def read(folder):
    results = []
    pins = []
    for device in (0, 1):
        raw = regular(folder/f'{device}.jsonl').read_bytes()
        require(not regular(folder/f'{device}.err').read_bytes(), 'Check diagnostic stderr')
        results.append([json.loads(row) for row in raw.splitlines()])
        pins.append(sha256(raw).hexdigest())
    return dict(sources=pins, **aggregate(results))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    group = cli.add_mutually_exclusive_group(required=True)
    group.add_argument('--device', type=int, choices=(0, 1))
    group.add_argument('--report', type=Path)
    args = cli.parse_args()
    if args.report:
        print(json.dumps(read(args.report), allow_nan=False, sort_keys=True))
    else:
        run(args.device)
