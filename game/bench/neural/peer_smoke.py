"""Exercise four full peer rotations with the pinned Scratch worker and CPU PPO.

Use the training interpreter from game/ after authenticating .neural/peers-e538
with peer_sources.py. Supply a fresh directory in .neural and a Windows
simulator. Both arms get the same eight deals per update, independent audits
and identical starting parameters, optimizer, sampling and shuffle state.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from index_replicates import fingerprint
from lagged_smoke import SCRIPTS, WORKER
from lagged_trial import same
from peer_fork import inject, MODULES, PINS
from peer_league import NAMES, PARENT, PEERS, require, ROLE_SEED, ROOT, SEEDS
from segment_plan import members, read_plan
import warm_plan as prior


def read(p):
    return json.loads(p.read_bytes())


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def copy(src, dest, expected):
    require(src.resolve(strict=True) == src.absolute() and digest(src) == expected, 'Wrong '+src.name)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with dest.open('xb') as f:
        f.write(src.read_bytes())
    require(digest(dest) == expected, 'Changed '+dest.name)


def prepare(directory, exe, seed):
    require(directory.parent == Path('.neural') and directory.absolute() == directory.resolve()
            and Path.cwd() == HERE.parents[1] and seed in SEEDS, 'Expected new local rehearsal')
    plan, lanes, files = read_plan(prior.TARGET)
    _, launch, payload = dual_queue.plan(prior.TARGET)
    require(fingerprint([plan, lanes, files]) == prior.PLAN and launch == prior.LAUNCH,
            'Wrong E475 worker package')
    directory.mkdir()
    directory = directory.resolve()
    name = NAMES[SEEDS.index(seed)]
    root = Path('.neural')/name
    omit = {'bun', prior.EXE, prior.PAST, prior.parent_file('warm-b')}
    require(omit <= files.keys(), 'Missing original controls')
    members(prior.TARGET, plan, files, overlay=directory, replace=omit)
    for filename in ('queue_native.py', 'queue_catalogue.py'):
        path, = [p for p in payload[2:] if p.name == filename]
        (directory/filename).write_bytes(path.read_bytes().replace(b'\r\n', b'\n'))
    scripts = directory/SCRIPTS
    for filename in PINS:
        path = scripts/filename
        path.write_bytes(inject(filename, path.read_bytes()))
    for filename in MODULES:
        with (scripts/filename).open('xb') as dest:
            dest.write((HERE/filename).read_bytes().replace(b'\r\n', b'\n'))
    for i, expected in enumerate(PEERS):
        p = ROOT/f'peer-{i}.pt'
        copy(p, directory/p, expected)
    copy(directory/prior.parent_file('warm-a'), directory/root/'scratch.pt', PARENT)
    workload = json.loads(subprocess.check_output(
        ['bun', scripts.parent/'rust/policy_probe.ts', '--seed', name+'-0',
         '--rounds', '4', '--shards', '1', '--shard', '0']))
    for i, r in enumerate(workload['rounds']):
        require(r['seed'] == f'{name}-0/{i}/0' and r['games'] == len(r['pairs']) == 432,
                'Unexpected work schedule')
        r.update(games=8, parallel=8, pairs=r['pairs'][:8])
    for lane in ('lane0', 'lane1'):
        (directory/root/(lane+'-workload.json')).write_text(json.dumps(workload))
    evidence = dict(seed=seed, peers=PEERS, initial=PARENT, simulator=digest(exe),
                    inputs={file: digest(scripts/file) for file in (*PINS, *MODULES)})
    (directory/root/'experiment.json').write_text(json.dumps(evidence))
    return root


def run(directory, root, lane, exe, seed, label):
    args = [str(root/(lane+'-workload.json')), str(root/lane), '--checkpoint', str(root/'scratch.pt'),
            '--runtime', 'bun', '--exe', str(exe), '--captions', '--forced-passes', '--stream-audit',
            '--repair-mismatches', '--audit-workers', '2', '--parallel', '8', '--iterations', '4',
            '--lr', '3e-06', '--kl-penalty', '0.2', '--entropy', '0.003', '--length', '16',
            '--batch', '1024', '--seed', str(seed), '--epochs', '2', '--resident', '--device', 'cpu',
            '--persistent-audit', '--overlap-credit', '--catalogue-padding', '--defer-hashes',
            '--packed-rollout', '--current-links', '--ppo-no-prefill']
    env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')
    log = directory/root/(label+'.log')
    with log.open('xb') as f:
        p = subprocess.run([sys.executable, '-IB', '-u', '-c', WORKER, str(SCRIPTS/'native.py'), *args],
                           cwd=directory, stdout=f, stderr=subprocess.STDOUT, env=env, timeout=480)
    if p.returncode:
        raise RuntimeError(log.read_text(errors='replace')[-1600:])


def evidence(directory, root, seed, lane, step):
    from peer_proof import check

    folder = directory/root/lane
    p = folder/f'{step:04d}'
    marker = read(p.with_suffix('.ready.json'))
    identity = marker['identity']
    require(identity['initial'] == PARENT and identity['worker'] == digest(directory/SCRIPTS/'native.py')
            and identity['experiment'] == digest(directory/root/'experiment.json')
            and identity['workload'] == digest(directory/root/(lane+'-workload.json')),
            'Changed peer rehearsal')
    for suffix, expected in marker['files'].items():
        require(suffix in ('.pt', '.audit.json', '.choices.json', '.json', 'args.json')
                and digest(folder/suffix if suffix == 'args.json' else p.with_suffix(suffix)) == expected,
                'Unexpected recovery or changed pilot file')
    require(marker['files'].keys() == {'.pt', '.audit.json', '.choices.json', '.json', 'args.json'},
            'Incomplete pilot receipt')
    log = marker['log']
    info = check(log, seed, lane, step, 8)
    audit = read(p.with_suffix('.audit.json'))
    require(audit['streamed'] is True and not audit['replayed'] and not audit['disputed']
            and [r['deal'] for r in audit['checked']] == list(range(8))
            and all('mismatch' not in r and r['winner'] in ('corp', 'runner') for r in audit['checked']),
            'Incomplete independent audit')
    update = log[-4]
    return dict(info=info, checkpoint=marker['files']['.pt'], choices=read(p.with_suffix('.choices.json')),
                audit=audit['checked'], learning=log[-3:-1], rng=[marker[k] for k in ('cpu', 'cuda', 'shuffle')],
                hashes=[update['rollout_sha256'], update['behavior_sha256'],
                        update['rotation']['all_behavior_sha256'], update['rotation']['roles_sha256']])


def compare(directory, root, seed):
    import torch
    from lagged_credit import rotation

    offset = SEEDS.index(seed)
    fixed, rotating = ('lane1', 'lane0') if offset % 2 else ('lane0', 'lane1')
    a, b = [[evidence(directory, root, seed, lane, i) for i in range(4)] for lane in (fixed, rotating)]
    require(all(a[0][k] == b[0][k] for k in ('audit', 'learning', 'rng', 'choices', 'hashes')),
            'Different first update on common rival')
    left, right = (torch.load(directory/root/lane/'0000.pt', map_location='cpu', weights_only=True)
                   for lane in (fixed, rotating))
    require(all(same(left[k], right[k]) for k in ('model', 'optimizer')), 'Different opening weights')
    # Before the second optimizer update, only the peer policy differs.
    roles = rotation(8, ROLE_SEED, 1)
    changed = [i for i, (x, y) in enumerate(zip(a[1]['choices'], b[1]['choices'], strict=True)) if x != y]
    require(len(a[1]['choices']) == 8 and all(roles[i] for i in changed),
            'Peer routing changed a self-play game')
    return dict(pilot=seed, fixed=[r['info'] for r in a], rotating=[r['info'] for r in b],
                changed_second=changed, restart=b[-1]['checkpoint'])


def restart(directory, root, seed, exe):
    """Resume the rotating arm before its fourth, previously unseen peer."""
    lane = 'lane0' if SEEDS.index(seed) % 2 else 'lane1'
    restored = directory.parent/(directory.name+'-restart')
    require(prepare(restored, exe, seed) == root, 'Changed trial')
    origin = directory/root/lane
    target = restored/root/lane
    target.mkdir()
    copy(origin/'args.json', target/'args.json', digest(origin/'args.json'))
    for step in range(3):
        evidence(directory, root, seed, lane, step)
        for suffix in ('.json', '.choices.json', '.audit.json', '.pt', '.ready.json'):
            p = origin/f'{step:04d}{suffix}'
            copy(p, target/p.name, digest(p))
    run(restored, root, lane, exe, seed, 'restart')
    after = evidence(restored, root, seed, lane, 3)
    require(after == evidence(directory, root, seed, lane, 3), 'Changed resumed peer result')
    return after['checkpoint']


def smoke(directory, exe, seed):
    root = prepare(directory, exe, seed)
    for lane in ('lane0', 'lane1'):
        run(directory, root, lane, exe, seed, lane)
    result = compare(directory, root, seed)
    require(restart(directory, root, seed, exe) == result['restart'], 'Wrong restart')
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--seed', type=int, choices=SEEDS, default=SEEDS[0])
    args = parser.parse_args()
    print(json.dumps(smoke(args.directory, args.exe.resolve(strict=True), args.seed), allow_nan=False))
