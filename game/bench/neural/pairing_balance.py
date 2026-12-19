"""Did reducing the expected strength gap make winners less predictable in E494?

Run from game/ with one BLAS thread. The E500 forecast is a diagnostic
trained on earlier play. Neither E494 winners nor development games enter it.
Use --transfer for a separate endpoint report against matched Hard controls.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_probe as pairing
from pairing_probe import encode, require, signature
import registration_pairing as lists
import registration_signal as signal


def fit(root):
    import window_plan
    import window_results
    spec = window_results.protocol()
    attempt, (job, _) = signal.inputs(root, spec, pairing.ARCHIVES)
    rows = sum(signal.samples(attempt, job, spec, window_plan, pairing.ARCHIVES, range(16)), [])
    model = signal.fit(rows)
    known = {g[:2] for g in rows}
    scores = lists.strengths(model, {d for pair in known for d in pair})
    require(len(rows) == 13760 and sha256(encode(sorted(scores.items()))).hexdigest() == lists.SCORES_SHA
            and sha256(encode(model.ratings[0], sort=True)).hexdigest() == pairing.RATINGS_SHA,
            'Changed E500 forecast')
    return model, known


def observations(files, lane):
    rows, families = [], set()
    for i in range(40):
        key = f'{lane}/{i:04d}'
        checks = json.loads(files[key+'.audit.json'])['checked']
        pairs = json.loads(files[key+'.json'])['pairs']
        require(len(pairs) == len(pairing.POOL), 'Incomplete E494 rotation')
        for j, ((c, r), audit) in enumerate(zip(pairs, checks, strict=True)):
            require(audit['deal'] == j and audit['winner'] in pairing.SIDES, 'Changed game or winner')
            if j < 430:
                families.add(lists.family(c, r))
                rows.append(signal.Game(signature(c), signature(r), 1 if audit['winner'] == 'corp' else -1, i))
    return rows, families


def metrics(rows, forecast):
    """Each arm uses its own favorite. Tied predictions get half credit."""
    y = np.array([g.outcome for g in rows])
    require(forecast.shape == y.shape and np.all(np.abs(forecast) <= 1) and np.all(abs(y) == 1),
            'Invalid forecast or outcome')
    return dict(favorite=(1 + y * np.sign(forecast)) / 2, distance=np.abs(forecast) / 2,
                brier=((forecast-y) / 2)**2, corp=(y == 1).astype(float))


def summarize(control, paired, rotations, mask):
    """Bootstrap a paired change over complete rotations, conditional on these policies."""
    groups, index, size = np.unique(rotations[mask], return_inverse=True, return_counts=True)
    require(len(groups) >= 2, 'Insufficient rotations')
    draws = np.random.default_rng(530).integers(len(groups), size=(2500, len(groups)))
    n = size[draws].sum(1)
    result = dict(games=int(size.sum()), rotations=len(groups))
    for name, old in control.items():
        a, b = old[mask], paired[name][mask]
        delta = np.bincount(index, weights=b-a)
        interval = np.quantile(delta[draws].sum(1)/n, [.025, .975])
        result[name] = dict(control=float(a.mean()), paired=float(b.mean()),
                            delta=float((b-a).mean()), paired95=interval.tolist())
    return result


def slices(control, paired, known):
    """Omit the shared opening. Hold out a whole slot if either pair was fitted."""
    require(all(a.rotation == b.rotation and a.corp == b.corp and (a.rotation or a == b)
                for a, b in zip(control, paired, strict=True)), 'Unmatched rotation, Corp list or opening')
    rotation = np.array([g.rotation for g in control])
    later = rotation > 0
    moved = np.array([a.runner != b.runner for a, b in zip(control, paired)])
    fresh = np.array([a[:2] not in known and b[:2] not in known for a, b in zip(control, paired)])
    return rotation, dict(all=later, moved=later & moved, fixed=later & ~moved,
                          moved_unseen=(rotation >= 16) & moved & fresh)


def compare(files, treatment, model, known):
    (a, before), (b, after) = [observations(files, f'lane{i}') for i in (1-treatment, treatment)]
    rotations, masks = slices(a, b, known)
    arms = [metrics(rows, model.predict(rows)[1]) for rows in (a, b)]
    return dict(original_families=len(before), lost=len(before-after), added=len(after-before),
                **{k: summarize(*arms, rotations, mask) for k, mask in masks.items()})


def transfer(files, hashes, cache, spec, device, treatment):
    """Join the fixed 12-by-12 endpoint grids to the verified treatment assignment."""
    from curve_results import PATHS, checked_panel
    from scorecard import SIDES, paired
    from structure_replicates import family_counts

    queue = json.loads(files['queue.json'])
    panels = []
    for slot in (1-treatment, treatment):
        label = f'lane{slot}-40'
        path = PATHS[label]
        panels.append(checked_panel(files, cache, queue, label, queue['args'][0]+'/'+path, hashes[path], spec))
    (old, control), (new, candidate) = panels
    require(old == new, 'Changed development settings or controls')
    controls = {}
    for seat in SIDES:
        for key, rivals in [('transfer', ('medium', 'guarded', 'past')), ('hard', ('hard',)),
                            ('medium+guarded', ('medium', 'guarded'))]:
            expected, = [r for r in device['detail']['rows'] if r['update'] == 40
                         and r['seat'] == seat and r['opponent'] == key]
            a, b = (paired(deals, seat, rivals) for deals in (control, candidate))
            require(a['hard_wins'] == b['hard_wins'] and a['wins'] == expected['control']
                    and b['wins'] == expected['paired'], 'Wrong control, seat or treatment')
            controls[seat+'/'+key] = [a, b]
    return dict(family=family_counts(control, candidate), control=controls)


def report(root, *, endpoints=False):
    import pairing_results as study
    if not endpoints:
        model, known = fit(root)
    spec = study.protocol()
    attempt, = (root/spec.root).glob('attempt-*')
    # Authenticate the terminal schedules, shared opening, audit sidecars,
    # learner hashes and endpoints before re-reading each sealed archive.
    proof = study.report(attempt)
    operator = json.loads((attempt/'pairing.verified.json').read_bytes())
    require(encode(operator, sort=True) == encode(proof, sort=True), 'Different operator proof')
    jobs, _ = study.heads.plan(attempt.parent, study=spec)
    results = {}
    for job, device in zip(jobs, proof['devices'], strict=True):
        name = job['name']
        require(name == device['job'], 'Wrong terminal archive')
        cache = {}
        files, hashes = study.heads.read_archive(attempt/(name+'.tar.gz'), job, device['archive'],
                                                 cache_hashes=cache, extended=True, curve=True)
        treatment = study.plan.TREATMENT[name]
        if endpoints:
            results[name] = transfer(files, hashes, cache, spec, device, treatment)
        else:
            results[name] = compare(files, treatment, model, known)
        del files
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--transfer', action='store_true')
    print(json.dumps(report(Path('.neural'), endpoints=parser.parse_args().transfer), allow_nan=False, indent=2))
