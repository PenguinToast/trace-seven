"""E440. Fixed three-policy development worker for the frozen E398 source tree.

This file travels alone beside the frozen package. Each pair has its own
opening grid and control namespace. No training or confirmation mode.
"""
import argparse
from hashlib import sha256
import json
from math import sqrt
import os
from pathlib import Path
from statistics import fmean, NormalDist, stdev
import sys
import time


SOURCE = Path('.neural/bounded-ab-source')
FROZEN = '82a7baf42d6a431d80c74949040c693c324358ddb814fd521a0cb520e26599bc'
PAST = '0b732a7a920840653e977a30841ddc324bcd57efba395a6b07f01dea85b8a32b'
MODELS = Path('.neural/policy-pair-e440')
PROFILE = 'manual-compact-9-pass'
CONFIG = dict(width=192, depth=3, mechanics=True)
SEEDS = {'pair-a': (541, 547), 'pair-b': (557, 563)}
ARMS = ('first', 'second', 'mean')
FIELD = ('medium', 'guarded')
RIVALS = (*FIELD, 'past', 'hard')
PARITY = 'e01b16632ca6fd940d4fd5222b7e2e8cc798bf0f8c9929020bea563efe05f335'


def require(test, message):
    if not test:
        raise ValueError(message)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def source_hash(root):
    files = sorted(((SOURCE/p.relative_to(root)).as_posix(), digest(p))
                   for p in root.rglob('*') if p.is_file() and '__pycache__' not in p.parts)
    return sha256(json.dumps(files, separators=(',', ':')).encode()).hexdigest()


def interval(scores):
    """Paired percentage points, clustering opponents and all policies by opening."""
    gain = fmean(scores)
    half = NormalDist().inv_cdf(.975)*stdev(scores)/sqrt(len(scores))
    return dict(pp=100*gain, paired95_pp=[100*max(-1., gain-half), 100*min(1., gain+half)])


def contrasts(panels):
    """Score the uniform weight mean against each parent and their mean win rate."""
    require(set(panels) == set(ARMS), 'Missing or unexpected policy')
    common, first = panels['first']
    require(common['pool'] == 'dev' and len(first) > 1
            and len(set(d.families for d in first)) == len(first), 'Expected a balanced development grid')
    for settings, games in panels.values():
        require(settings == common and len(games) == len(first), 'Changed development settings')
        for a, b in zip(first, games, strict=True):
            require((a.identities, a.labels, a.lists) == (b.identities, b.labels, b.lists)
                    and a.winners.keys() == b.winners.keys() and not b.capped
                    and all(a.winners[k] == b.winners[k] for k in a.winners if 'net' not in k),
                    'Changed pairing, controls or incomplete game')
    rows = []
    groups = {'medium+guarded': FIELD, **{op: (op,) for op in RIVALS}}
    for seat in ('corp', 'runner'):
        for opponent, rivals in groups.items():
            keys = [('net', r) if seat == 'corp' else (r, 'net') for r in rivals]
            counts = {k: [sum(d.winners[p] == seat for p in keys) for d in panels[k][1]]
                      for k in ARMS}
            changes = {k: [] for k in (*ARMS[:2], 'parents')}
            for a, b, c in zip(*(counts[k] for k in ARMS), strict=True):
                for label, ref in zip(changes, (a, b, (a+b)/2), strict=True):
                    changes[label].append((c-ref)/len(keys))
            rows.append(dict(seat=seat, opponent=opponent, games=len(first)*len(keys),
                             wins={k: sum(v) for k, v in counts.items()},
                             mean_minus={k: interval(v) for k, v in changes.items()}))
    return rows


def plan(pair, manifest, sha, smoke, cpu_dev=False):
    require(not (smoke and cpu_dev), 'Choose either smoke or CPU development')
    require(tuple(manifest['seeds']) == SEEDS[pair] and manifest['pair'] == pair
            and manifest['source'] == FROZEN and manifest['profile'] == PROFILE and manifest['config'] == CONFIG
            and manifest['parity_inputs'] == PARITY and manifest['inference_only'] is True
            and manifest['teacher_free'] is True and manifest['update'] == 40, 'Wrong E440 manifest')
    digests = manifest['digests']
    require(set(digests) == set(ARMS) and len(set(digests.values())) == 3, 'Expected three distinct candidates')
    order = ARMS if pair == 'pair-a' else ARMS[::-1]
    return dict(pair=pair, manifest=sha, digests=digests, seeds=list(SEEDS[pair]), past=PAST,
                smoke=smoke, cpu_dev=cpu_dev, deals=pair+('-smoke' if smoke else '')+'-dev',
                order=list(order), games=2 if smoke else 144)


def check_files(args, job):
    require(digest(args.past) == PAST and digest(args.bundle/'manifest.json') == job['manifest']
            and all(digest(args.bundle/(k+'.pt')) == v for k, v in job['digests'].items()),
            'Changed evaluation inputs')


def run(argv):
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('trial', type=Path)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--bundle', required=True, type=Path)
    parser.add_argument('--past', required=True, type=Path)
    parser.add_argument('--manifest', required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--smoke', action='store_true')
    mode.add_argument('--cpu-dev', action='store_true')
    args = parser.parse_args(argv)
    root = args.directory
    pair = root.name
    require(root == Path('.neural')/pair and root.resolve() == Path.cwd()/root and pair in SEEDS
            and args.bundle == MODELS/pair and args.past == Path('.neural/long-d/horizon-past.pt')
            and args.trial == SOURCE/'bench/neural/native_trial.py' and source_hash(SOURCE) == FROZEN,
            'Expected the frozen E398 source and E440 inputs')
    manifest = (args.bundle/'manifest.json').read_bytes()
    require(sha256(manifest).hexdigest() == args.manifest, 'Manifest signature changed')
    job = plan(pair, json.loads(manifest), args.manifest, args.smoke, args.cpu_dev)
    check_files(args, job)
    cpu = args.smoke or args.cpu_dev
    if cpu:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    sys.path.insert(0, str(args.trial.resolve().parent))
    import torch
    import profile_trial
    torch.set_num_threads(2)
    require(torch.cuda.is_available() != cpu, 'Unexpected device for this evaluation')
    args.games = args.parallel = job['games']
    args.deals = job['deals']
    args.runtime = 'bun'
    args.workers = 2 if args.smoke else 12
    args.control_cache = Path(str(root)+'-controls')
    require(not args.control_cache.exists() and not root.exists(), 'Refusing stale controls or panels')
    root.mkdir()
    (root/'queue.json').write_text(json.dumps(job, indent=2), encoding='utf8')
    panels, seconds = {}, {}
    for i, arm in enumerate(job['order']):
        start = time.monotonic()
        panels[arm] = profile_trial.evaluate_candidate(args, arm, args.bundle/(arm+'.pt'), 'v9-pass')
        seconds[arm] = time.monotonic()-start
        check_files(args, job)
        for rival in RIVALS:
            lines = [json.loads(x) for x in (root/arm/(rival+'.log')).read_bytes().splitlines()]
            receipt, = [x for x in lines if 'control_cache_hits' in x]
            controls = args.games*(1 if rival == 'hard' else 2)
            hits = controls if i else 0
            require(receipt['control_cache_hits'] == hits and receipt['control_games'] == controls
                    and receipt['challenger_games'] == 2*args.games
                    and [x['arena']['games'] for x in lines if 'arena' in x]
                    == ([] if i else [controls])+[2*args.games], 'Unexpected control reuse or live population')
    study = dict(rows=contrasts(panels), seconds=seconds)
    (root/'study.json').write_text(json.dumps(study, indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    run(sys.argv[1:])
