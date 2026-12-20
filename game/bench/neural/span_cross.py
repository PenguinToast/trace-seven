"""E623 and E651. Manual development matches with another compact Scratch lineage."""
import argparse
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache, reference_hash
from dual_report import digest, require
from queue_span import MID, PARENTS, ROUNDS, SEEDS
import published_window
import curve_recoveries as review


PROFILE = 'manual-compact-9-pass'
OPENINGS = 96
MIDPOINTS = {
    'a0': '0add5d9b04e11257c1c8b01d2d4ea2cf6237b99a349d0717e34970208aa36319',
    'a1': '15ee4d35128790580337ce654b7cdc8a6ce0d08d5a9c61dc5a4d79eca6fc904c',
    'b0': 'c5bf263bda66e31bd6f055c4c858b09785e0298d99c54fd6de0d6b2517c01e9b',
    'b1': '40b474ced2d9c989e360d4ad74be3e40db683143185b96269c2e7c2e0d4ba390',
}
ADAM_STEPS = dict(a0=127374, a1=126412, b0=128636, b1=128160)
ENDPOINTS = {
    'a0': '8533ea2967016bb57c882dcc6e0c3a7974a1107055d17a4be16efa38044d1a39',
    'a1': '6f410367f9296a25a8ee529da2e45dc3e52edb971a48477969d162382b294fb3',
    'b0': '64ddde24dd6ad8886698d3e4dac7c8bee60e097a3f120a625a48e2bfc0b73c47',
    'b1': 'bdf2a3042088c085bd7b4028e96f96b9c5768d740571ebb9307e592b95439e36',
}
REFERENCE = 'f927cc86caf8ca8e13ebd309c19e091427818703d081fac615a9926bbdc33e86'


def stage(attempt, root, *, end=False):
    rounds, expected = (ROUNDS, ENDPOINTS) if end else (MID, MIDPOINTS)
    require(not root.exists() and attempt.is_absolute(), 'Choose fresh offline output')
    spec = review.curve_results.study_for(attempt.parent)
    jobs, _ = review.heads.plan(attempt.parent, study=spec)
    require({j['name'] for j in jobs} == set(PARENTS), 'Wrong training campaign')
    staged, source = {}, {}
    for job in jobs:
        name = job['name']
        arm = name[-1]
        files, manifest, sha = published_window.read(attempt, job)
        # The bounded archive reader authenticates but discards large tensors.
        # Reopen exactly those bytes, reading only these three regular members.
        raw = (attempt/(name+'.tar.gz')).read_bytes()
        require(digest(raw) == sha, 'Publication changed during staging')
        with tarfile.open(fileobj=BytesIO(raw), mode='r:gz') as archive:
            for key in ('scratch.pt', *(f'lane{i}/{rounds-1:04d}.pt' for i in (0, 1))):
                entry = archive.getmember(job['outputs'][0]+'/'+key)
                require(entry.isfile() and 0 < entry.size <= 64 << 20, 'Invalid weights')
                files[key] = archive.extractfile(entry).read()
        del raw
        require(manifest['count'] >= 2*rounds and (not end or manifest['terminal'])
                and digest(files['scratch.pt']) == PARENTS[name], 'Incomplete snapshot or wrong parent')
        staged[arm] = files['scratch.pt']
        source[arm] = dict(archive=sha, count=manifest['count'])
        for i, seed in enumerate(SEEDS[name]):
            stem = f'lane{i}/{rounds-1:04d}'
            row = json.loads(files[stem+'.ready.json'])
            flags = row['identity']['args']
            require(row['identity']['initial'] == PARENTS[name]
                    and flags[flags.index('--seed')+1] == str(seed)
                    and row['files']['.pt'] == digest(files[stem+'.pt'])
                    and row['log'][2]['iteration'] == rounds-1, 'Wrong training prefix')
            staged[arm+str(i)] = files[stem+'.pt']
        del files
    proof = dict(source=source, weights={k: digest(v) for k, v in staged.items()})
    require(expected.items() <= proof['weights'].items(), 'Unexpected training snapshot')
    root.mkdir()
    for key, data in staged.items():
        (root/(key+'.pt')).write_bytes(data)
    (root/'source.json').write_text(json.dumps(proof))
    return proof


def settings(arm):
    return dict(seed='cross-e623-'+arm, pool='dev', parallel=96, workers=4, groups=1, maxSteps=6000,
                manual=True, headless=True, runtime='bun', binary=False, version=2, deterministic=True,
                temperature=.6, profile=False)


def schedule(rival):
    jobs = []
    for i in range(OPENINGS):
        for tag in ('hard', 'net'):
            jobs.append(dict(index=i, corp=tag, runner=rival))
            if tag != rival:
                jobs.append(dict(index=i, corp=rival, runner=tag))
    return jobs


def play(root, arm, *, extend=None):
    import numpy as np
    import torch
    import arena
    from model import load
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('highest')
    anchor = 'b' if arm == 'a' else 'a'
    source = (root/'source.json').read_bytes()
    ids = json.loads(source)['weights']
    expected = ENDPOINTS if extend else MIDPOINTS
    require(reference_hash() == REFERENCE and expected.items() <= ids.items()
            and ids[anchor] == PARENTS['span-'+anchor]
            and ids[arm] == PARENTS['span-'+arm], 'Wrong parent or referee')
    spec = None
    models = {}
    for key in (arm, arm+'0', arm+'1', anchor):
        raw = (root/(key+'.pt')).read_bytes()
        require(digest(raw) == ids[key], 'Changed policy')
        if spec is None:
            spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
        net, record = load(BytesIO(raw), spec, 'cpu')
        require(record['metadata']['teacher_free'] is True and spec['profile'] == PROFILE
                and net.config == dict(width=192, depth=3, mechanics=True), 'Unexpected player')
        models[key] = net.eval().requires_grad_(False)
    inference = dict(device='cpu', profile=PROFILE, threads=1, deterministic=True, dtype='float32',
                     torch=torch.__version__, numpy=np.__version__, python=sys.version, temperature=1.,
                     precision=torch.get_float32_matmul_precision())
    config = settings(arm)
    for rival in ('hard', 'past'):
        jobs = schedule(rival)
        candidates = (arm+'0', arm+'1') if extend else (arm, arm+'0', arm+'1')
        for key in candidates:
            dest = root/(key+'-'+rival+'.json')
            if dest.exists():
                continue
            networks = {'net': models[key]}
            if rival == 'past':
                networks['past'] = models[anchor]
            # The arena binds profiles from loaded policies. Include the
            # compact opponent profile explicitly in its control identity.
            cache = ControlCache((extend or root)/'cache', config, jobs, REFERENCE, 17, True,
                                 ids[anchor] if rival == 'past' else None, inference)
            if extend:
                original = json.loads((extend/f'{arm}-{rival}.json').read_bytes())
                require(original['inference'] == inference and original['cache'] == cache.key
                        and original['pilot'] == ids[arm] and cache.path.is_file(),
                        'Use the original parent, runtime and controls')
            torch.manual_seed(17)
            def simulate(group):
                require(not extend or all('net' in (g['corp'], g['runner']) for g in group),
                        'Missing original reference')
                return arena.play(config, group, networks, True)[0]
            outcomes = cache.run(simulate)
            require(not extend or (cache.hits == len(cache.controls) and cache.checksum == original['control']),
                    'Changed original controls')
            require(all(r.get('winner') in ('corp','runner') for r in outcomes)
                    and reference_hash() == REFERENCE, 'Unfinished game or changed referee')
            cache.commit()
            report = dict(source=digest(source), config=config, reference=REFERENCE, pilot=ids[key],
                          rival=ids[anchor] if rival == 'past' else rival, inference=inference,
                          cache=cache.key, control=cache.checksum, hits=cache.hits, results=outcomes)
            with dest.open('x') as out:
                json.dump(report, out, allow_nan=False)
            print(key, rival, cache.hits, digest(dest.read_bytes()), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument('--stage', type=Path)
    action.add_argument('--play', choices=('a','b'))
    parser.add_argument('--extend', type=Path, help='score only update 240 using the original E623 reference')
    args = parser.parse_args()
    if args.stage:
        print(json.dumps(stage(args.stage.resolve(strict=True), args.root, end=bool(args.extend))))
    else:
        play(args.root, args.play, extend=args.extend)
