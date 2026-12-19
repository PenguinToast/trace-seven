"""Authenticate the four E449 Scratch peers without deserializing any weights.

From game/ run python -IB bench/neural/peer_sources.py ATTEMPT for a
read-only check. Add --stage EMPTY_DIR to copy the original update-40
containers in A0, A1, B0, B1 order. AdamW ages come from the two verified
passes per update. Only the learner resumes an optimizer in a peer trial.
"""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import sys
import tarfile


PEERS = (
    '59fe11513eae19b77a32ece5c7a05323419ab1c2c1d9aae09e8cd0f70bd4c52c',
    '422344e1fea57be6c505b8733812ed4b1df2ae2ac758fc9f045e07f9df45611e',
    'e634cc74381aa34763eb16f0d562e8eaca32d0c5147b9bd53b0130dae1e94ba3',
    '1291a65a4356bb2ea69ca36464391ab835b348ea9d798a46484cd530ff1d0389',
)
SEEDS = (619, 631, 641, 643)
ADAM_STEPS = (15390, 15128, 15216, 15076)
ARCHIVES = {
    'window-a': '7728908430f0a269ebe82cb68037735efb06ca19e9015dcd96ec5646f0e65361',
    'window-b': 'af10f16e45204fa516b2e9c4e96998ae162732f91b6d9e43829a1c7d48b3a620',
}


def _require(ok, reason):
    if not ok:
        raise ValueError(reason)


def _lineage(files, _panels):
    """The original E449 reader checks the workload, evidence and marker identity."""
    import warm_rate
    from queue_warm import PAST_SHA

    queue, experiment = (json.loads(files[k+'.json']) for k in ('queue', 'experiment'))
    _require(queue['worker'] == warm_rate.ORIGINAL and queue['past'] == PAST_SHA
             and queue['parent'] == experiment['parent'] == warm_rate.FULL
             and experiment['initial'] == warm_rate.TRANSFER and experiment['profile'] == 'v9-pass'
             and experiment['teacher_free'] is True, 'Wrong Scratch lineage or reserved opponent')
    for lane in ('lane0', 'lane1'):
        for i in range(40):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            update, = (r for r in log if 'iteration' in r)
            audit, = (r for r in log if 'verified' in r)
            _require(update['iteration'] == i and update['teacher_free'] is True
                     and update['games'] == audit['verified'] == 432 and log[-1]['effective_lr'] == warm_rate.BASE,
                     f'Invalid teacher-free peer update {lane}/{i:04d}')
    return sha256(files['experiment.json']).hexdigest()


def _peers(devices):
    import warm_rate
    from queue_warm import PAST_SHA

    excluded = {warm_rate.TRANSFER, warm_rate.FULL, PAST_SHA,
                *(p['checkpoint'] for p in warm_rate.PARENTS.values())}
    _require(len(set(PEERS)) == 4 and not excluded.intersection(PEERS), 'Repeated peer or reserved checkpoint')
    result = []
    for name, device in zip(ARCHIVES, devices, strict=True):
        _require(device['job'] == name and device['archive'] == ARCHIVES[name]
                 and device['initial'] == warm_rate.TRANSFER, 'Wrong E449 archive or transfer')
        for slot, lane in enumerate(('lane0', 'lane1')):
            i = len(result)
            training = device['training'][lane]
            path = lane+'/0039.pt'
            _require(device['seeds'][slot] == SEEDS[i]
                     and device['endpoints'][lane] == device['window']['measured'][path] == PEERS[i]
                     and training['updates'] == 40 and training['epochs'] == 2 and training['games'] == 17280
                     and device['coverage'][lane]['backward'] == ADAM_STEPS[i],
                     f'Wrong E449 peer, seed or optimizer age at {name}/{lane}')
            result.append(dict(job=name, lane=slot, seed=SEEDS[i], checkpoint=PEERS[i],
                               archive=ARCHIVES[name], experiment=device['detail'], initial=device['initial'],
                               update=40, games=training['games'], adam_steps=ADAM_STEPS[i]))
    return tuple(result)


def verify(attempt: Path):
    """Recheck the pinned deployment, both terminal archives and all 160 updates."""
    import window_results

    _require(attempt.is_dir() and attempt.resolve() == attempt.absolute(), 'Expected a real E449 attempt')
    for name, expected in ARCHIVES.items():
        path = attempt/(name+'.tar.gz')
        _require(path.is_file() and path.resolve() == path.absolute(), 'Missing or linked E449 archive')
        with path.open('rb') as src:
            _require(file_digest(src, 'sha256').hexdigest() == expected, 'Wrong E449 archive digest')
    return _peers(window_results.report(attempt, detail=_lineage)['devices'])


def _read_pair(attempt, name, pair):
    """Recheck the file being copied, including each exact member selected by lane."""
    members = {f'.neural/{name}/lane{i}/0039.pt': row['checkpoint'] for i, row in enumerate(pair)}
    found = {}
    with (attempt/(name+'.tar.gz')).open('rb') as src:
        _require(file_digest(src, 'sha256').hexdigest() == ARCHIVES[name], 'Changed archive before staging')
        src.seek(0)
        with tarfile.open(fileobj=src, mode='r|gz') as archive:
            for entry in archive:
                if entry.name not in members:
                    continue
                _require(entry.isreg() and not entry.issparse() and entry.name not in found
                         and 0 < entry.size <= 64 << 20, 'Invalid E449 peer member')
                data = archive.extractfile(entry).read()
                _require(sha256(data).hexdigest() == members[entry.name], 'Changed E449 peer bytes')
                found[entry.name] = data
    _require(found.keys() == members.keys(), 'Missing E449 peer member')
    return tuple(found[k] for k in members)


def _empty(dest):
    _require(dest.is_dir() and dest.resolve() == dest.absolute() and not any(dest.iterdir()),
             'Expected an empty real peer directory')


def _stage(attempt, dest, rows):
    # Read both authenticated pairs before publishing any file. Never use
    # archive-supplied paths as destinations, even for the selected members.
    data = tuple(blob for i, name in enumerate(ARCHIVES)
                 for blob in _read_pair(attempt, name, rows[2*i:2*i+2]))
    _empty(dest)
    paths = tuple(dest/f'peer-{i}.pt' for i in range(4))
    for path, blob, expected in zip(paths, data, PEERS, strict=True):
        with path.open('xb') as out:
            out.write(blob)
        with path.open('rb') as src:
            _require(file_digest(src, 'sha256').hexdigest() == expected, 'Changed staged peer')
    return paths


def stage(attempt: Path, dest: Path) -> tuple[Path, ...]:
    _empty(dest)
    return _stage(attempt, dest, verify(attempt))


if __name__ == '__main__':
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--stage', type=Path, metavar='EMPTY_DIR')
    args = parser.parse_args()
    if args.stage:
        _empty(args.stage)
    rows = verify(args.attempt)
    if args.stage:
        _stage(args.attempt, args.stage, rows)
    print(json.dumps(rows, allow_nan=False))
