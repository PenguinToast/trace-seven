"""E477. Resume E455 B from 37 local commits, replacing one primary rollout.

Invoke beside queue_tail.py with the unchanged arguments in jobs.json and
the usual stdout/stderr redirection to reports/tail-b.log. No sparse restore
or fresh launch. Verify the archived announcement after the E455 checks.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
import tarfile
from unittest.mock import patch


ROOT = Path('.neural/tail-b')
ROUND = ROOT/'lane0/0019.json'
MARKER = ROUND.with_suffix('.ready.json')
FAILED = ROUND.with_suffix('.failed.json')
PREVIOUS = ROOT/'lane0/0018.ready.json'
ORIGINAL = Path('.neural/progress-e459')
EXE = Path('.neural/progress-e477')
RECORD = Path('.neural/tail-b-repair.json')
REPORT = Path('reports/tail-b.log')
WORKER = Path('.neural/bounded-ab-source/bench/neural/native.py')
STARTS = [19, 18]
PRIMARY = ('.provisional.json', '.disputed.json', '.choices.json')
REPAIR = dict(
    job='tail-b', lane='lane0', iteration=19, prefix_games=432, prefix_choices=163448,
    job_sha256='73f7c34d90e590f77078cf94580f446a179c85b9f67a252047e774ac7476a2a0',
    workload='a2ad10e2b6b15d79dbfc9e67e57044c9ae15ea3a205d55a47aa530776c5d39da',
    failed='ec6357ae4a73be2eb84ad436357d13cebddfc0df55f4f7c428a26efbf77e80b2',
    previous='38d725c138c6c318c28c49a9aad7c1981d557c57e2bfda9b0a7a701eb0d03ef0',
    original='2296c4bc7dec6e2eccee0839484f624833cb5275fff93721d9ada8f3d1d050a9',
    replacement='d94a8d0c4441c8ca3f6040b0f41e33dc4f2f7dc14b642a91f98279b5fda46830',
    manifest='016cf66ad5b834013e8971b38bd2d9146896f37d178c4df21591998d2b8c30a0',
    sources='616d68894fb3ad98f87713b805fde9c4a657fffe1791fa5bac63d51cddc1e189',
    baseline='872804c84207faeab343171e9fbbc0ac5fa8739a',
    changed='bench/rust/src/run/breach_cards.rs',
)


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(path):
    require(path.is_file() and path.resolve(strict=True) == path.absolute(), 'Unsafe repair file')
    return sha256(path.read_bytes()).hexdigest()


def encode(data):
    return json.dumps(data, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()


def evidence():
    require(all(re.fullmatch('[a-f0-9]{64}', REPAIR[k]) for k in ('replacement', 'sources'))
            and REPAIR['replacement'] != REPAIR['original'], 'Unpinned E477 repair')
    return dict(REPAIR, launcher=sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest())


def _receipt(raw):
    row = json.loads(raw)
    log = row['log']
    primary = next((row['files'][k] for k in PRIMARY if k in row['files']), '')
    require(re.fullmatch('[a-f0-9]{64}', primary)
            and row['files']['.json'] == REPAIR['workload'] and log[-1]['tail_policy'] is True
            and [r['verified'] for r in log if 'verified' in r] == [432]
            and [r['iteration'] for r in log if 'iteration' in r] == [19],
            'Changed E477 training receipt')
    return dict(evidence(), marker_sha256=sha256(raw).hexdigest(), primary_sha256=primary)


def verify(log, marker):
    """Check the archived job log against the original, unmodified ready marker."""
    receipt = _receipt(marker)
    lines = [s for s in log.splitlines() if s.startswith(b'{"tail_repair":')]
    require(lines == [encode(dict(tail_repair=receipt))], 'Missing or changed E477 announcement')
    return receipt


def verify_archive(path, files):
    """After window_results.terminal, read only the log omitted by heads.read_archive."""
    require(sha256(files['lane0/0018.ready.json']).hexdigest() == REPAIR['previous'],
            'Changed E477 predecessor')
    with tarfile.open(path, 'r|gz') as archive:
        for entry in archive:
            if entry.name == REPORT.as_posix():
                require(entry.isfile() and 0 < entry.size <= 8 << 20, 'Invalid tail-b log')
                with archive.extractfile(entry) as log:
                    receipt = verify(log.read(), files['lane0/0019.ready.json'])
                primary = next((files['lane0/0019'+k] for k in PRIMARY if 'lane0/0019'+k in files), b'')
                require(sha256(primary).hexdigest() == receipt['primary_sha256'], 'Changed E477 reroll')
                return receipt
    raise ValueError('Missing E477 log')


def _check():
    evidence()
    require(not os.path.lexists(MARKER) and not os.path.lexists(RECORD)
            and digest(PREVIOUS) == REPAIR['previous'] and digest(ROUND) == REPAIR['workload']
            and digest(ORIGINAL) == REPAIR['original'] and digest(EXE) == REPAIR['replacement'],
            'Changed or already committed E477 repair')


def recover(tail, arena, folder):
    """Run in the lane0 process only. The queue still owns restore, audit and save."""
    play, commit = arena.play, tail.queue.receipt
    primary = None

    def selected(*args, **kwargs):
        nonlocal primary
        sim = kwargs['simulator']
        if sim.workload != ROUND or sim.reference:
            return play(*args, **kwargs)
        _check()
        # queue_native moved all uncommitted .json artifacts out of the way.
        partial = FAILED.with_suffix('.json.partial')
        require(primary is None and sim.exe == ORIGINAL and sim.shadow and sim.retry is None
                and sim.audit is not None and sim.save_failure and sim.defer_hashes
                and sim.spec == json.loads(ROUND.read_bytes()) and sim.spec['games'] == 432
                and sim.spec['seed'] == 'tail-b-0/19/0'
                and digest(partial) == REPAIR['failed'],
                'Changed E477 shadow invocation')
        old = json.loads(partial.read_bytes())
        with patch.object(sim, 'exe', EXE):
            result = play(*args, **kwargs)
        # Capture the Rust choices before native can replace any retired or
        # disputed streams. The original tape has no trusted outcomes.
        require(len(old) == len(sim.trace) == REPAIR['prefix_games']
                and sum(map(len, old)) == REPAIR['prefix_choices'], 'Changed E477 prefix dimensions')
        for i, (before, after) in enumerate(zip(old, sim.trace, strict=True)):
            require(before and after[:len(before)] == before, f'E477 changed failed prefix at deal {i}')
        primary = sha256(json.dumps(sim.trace).encode()).hexdigest()
        return result

    def publish(path, row):
        if path != MARKER:
            return commit(path, row)
        _check()
        receipt = _receipt(json.dumps(row, allow_nan=False).encode())
        require(primary and receipt['primary_sha256'] == primary, 'Missing or changed repaired shadow')
        commit(path, row)
        require(digest(path) == receipt['marker_sha256'], 'Changed E477 marker')
        with RECORD.open('xb') as out:
            out.write(encode(receipt))
            out.flush()
            os.fsync(out.fileno())
        # The dual worker redirects stdout to lane0.log. Only inherited stderr
        # goes straight to reports/tail-b.log and stays out of native metrics.
        print(encode(dict(tail_repair=receipt)).decode(), file=sys.stderr, flush=True)

    with patch.object(arena, 'play', selected), patch.object(tail.queue, 'receipt', publish):
        tail.child(folder, 0)
    require(primary and RECORD.read_bytes() == encode(_receipt(MARKER.read_bytes())), 'Missing E477 receipt')


def main(argv):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import queue_tail as tail
    require(digest(Path(tail.__file__)) == '5eeee8a62d91fe80b84d7f332174af55a80114d3fab8c48ea0cacf895f1d6ae0'
            and 'TRACE7_WINDOW_SHA256' not in os.environ and not os.path.lexists(ROOT/'window.json'),
            'Expected the original E455 harness and physical restore')
    if len(argv) == 2 and argv[1] in ('0', '1'):
        folder, slot = Path(argv[0]), int(argv[1])
        info = tail.queue.read(folder/'run.json')
        require(os.environ['TRACE7_WINDOW_JOB_SHA256'] == REPAIR['job_sha256']
                and info['starts'] == STARTS and info['rounds'] == 40 and not info['smoke']
                and not info['serial'] and Path(info['script']) == WORKER, 'Changed E477 child')
        if slot == 1:
            return tail.child(folder, slot)
        require(digest(WORKER.with_name('arena.py')) == tail.SCRIPTS['arena.py'], 'Changed E455 actor')
        sys.path.insert(0, str(WORKER.resolve(strict=True).parent))
        import arena
        require(Path(arena.__file__).resolve() == WORKER.with_name('arena.py').resolve(),
                'Unexpected actor module')
        return recover(tail, arena, folder)
    request = tail.job(argv)
    require(argv == request['args'] and sha256(encode(request)).hexdigest() == REPAIR['job_sha256']
            and tail.queue.read(ROOT/'queue.json')['args'] == argv[1:]
            and digest(FAILED) == REPAIR['failed'], 'Wrong E455 repair arguments or failed prefix')
    _check()
    for slot, count in enumerate(STARTS):
        lane = ROOT/f'lane{slot}'
        require(sorted(lane.glob('*.ready.json')) == [lane/f'{i:04d}.ready.json' for i in range(count)]
                and all((lane/f'{i:04d}.pt').is_file() for i in range(count)),
                'Expected exactly 37 physical commits')
    with patch.object(tail, '__file__', __file__):
        tail.main(argv)
    require(RECORD.read_bytes() == encode(verify(REPORT.read_bytes(), MARKER.read_bytes())),
            'Changed local E477 receipt')


if __name__ == '__main__':
    main(sys.argv[1:])
