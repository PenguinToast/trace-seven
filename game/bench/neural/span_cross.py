"""E623. Independent manual development matches with another compact Scratch lineage."""
import argparse
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache, reference_hash
from dual_report import digest, require
from queue_span import MID, PARENTS, SEEDS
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
REFERENCE = 'f927cc86caf8ca8e13ebd309c19e091427818703d081fac615a9926bbdc33e86'


def stage(attempt, root):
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
            for key in ('scratch.pt', *(f'lane{i}/{MID-1:04d}.pt' for i in (0, 1))):
                entry = archive.getmember(job['outputs'][0]+'/'+key)
                require(entry.isfile() and 0 < entry.size <= 64 << 20, 'Invalid weights')
                files[key] = archive.extractfile(entry).read()
        del raw
        require(manifest['count'] >= 2*MID and digest(files['scratch.pt']) == PARENTS[name],
                'Missing midpoint or wrong parent')
        staged[arm] = files['scratch.pt']
        source[arm] = dict(archive=sha, count=manifest['count'])
        for i, seed in enumerate(SEEDS[name]):
            stem = f'lane{i}/{MID-1:04d}'
            row = json.loads(files[stem+'.ready.json'])
            flags = row['identity']['args']
            require(row['identity']['initial'] == PARENTS[name]
                    and flags[flags.index('--seed')+1] == str(seed)
                    and row['files']['.pt'] == digest(files[stem+'.pt'])
                    and row['log'][2]['iteration'] == MID-1, 'Wrong training prefix')
            staged[arm+str(i)] = files[stem+'.pt']
        del files
    proof = dict(source=source, weights={k: digest(v) for k, v in staged.items()})
    require(MIDPOINTS.items() <= proof['weights'].items(), 'Unexpected training snapshot')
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


def play(root, arm):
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
    require(reference_hash() == REFERENCE and MIDPOINTS.items() <= ids.items()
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
        for key in (arm, arm+'0', arm+'1'):
            dest = root/(key+'-'+rival+'.json')
            if dest.exists():
                continue
            networks = {'net': models[key]}
            if rival == 'past':
                networks['past'] = models[anchor]
            # The arena binds profiles from loaded policies. Include the
            # compact opponent profile explicitly in its control identity.
            cache = ControlCache(root/'cache', config, jobs, REFERENCE, 17, True,
                                 ids[anchor] if rival == 'past' else None, inference)
            torch.manual_seed(17)
            outcomes = cache.run(lambda group: arena.play(config, group, networks, True)[0])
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
    args = parser.parse_args()
    if args.stage:
        print(json.dumps(stage(args.stage.resolve(strict=True), args.root)))
    else:
        play(args.root, args.play)
