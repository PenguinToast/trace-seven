"""Replay all accepted games from a verified two-device Scratch curve.

From game/ with the corresponding archives, run
python -IB bench/neural/curve_replay.py ATTEMPT --exe PATH --sha256 HASH.
Compares ordered policy frames, selected action indices, terminal outcomes,
steps and forced passes to the original independent TypeScript receipts.
Add --snapshot PATH for one backed-up, nonterminal sparse archive from that
attempt. It can be a private copy if the worker is rotating the live file.
Only accepted choices are available here. Disputed originals need a separate
targeted replay. No policy inference or checkpoint deserialization.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
from time import monotonic

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require


def check_frames(stream, replies, choices, expected, parallel):
    """Hash each deal separately. The simulator can refill slots between batches."""
    n = len(choices)
    require(n == len(expected) and n >= parallel > 0, 'Changed game population')
    hashes = [sha256() for _ in range(n)]
    at = [0]*n
    seen = set()
    while True:
        header = stream.read(16)
        require(len(header) == 16, 'Simulator stopped before terminal frame')
        magic, length, count, finished = struct.unpack('<4I', header)
        require(magic == 0x37545003 + 31 and 0 < length <= 1 << 29
                and count <= parallel and finished <= parallel, 'Wrong current-links batch')
        data = stream.read(length)
        require(len(data) == length, 'Short replay frame')
        offset = 0
        for _ in range(finished):
            i, winner, steps, passes = struct.unpack_from('<4I', data, offset)
            offset += 16
            require(i < n and i not in seen and at[i] == len(choices[i]) and winner < 2
                    and steps == passes + at[i], 'Repeated, capped or incomplete deal')
            actual = dict(deal=i, winner=('corp', 'runner')[winner], steps=steps,
                          passes=passes, digest=hashes[i].hexdigest())
            if actual != expected[i]:
                raise ValueError(f'Deal {i} differs from TS {actual} != {expected[i]}')
            seen.add(i)
        require(count == min(parallel, n-len(seen)), 'Wrong number of live slots')
        batch, answers = set(), bytearray()
        for _ in range(count):
            i, size = struct.unpack_from('<II', data, offset)
            offset += 8
            require(i < n and i not in seen and i not in batch and at[i] < len(choices[i]),
                    'Unknown or repeated decision')
            batch.add(i)
            frame = data[offset:offset+size*2]
            offset += size*2
            board, menu, pick, reward, seat = struct.unpack_from('<5h', frame)
            require(len(frame) == size*2 and size == 52+board*33+menu*36 and board > 0
                    and seat in (0, 1) and pick == -1 and reward == 0 and frame.endswith(b'\xff\xff'*board),
                    'Unexpected schema or visible training targets')
            choice = choices[i][at[i]]
            require(type(choice) is int and 0 <= choice < menu, 'Invalid selection')
            answer = struct.pack('<I', choice)
            hashes[i].update(struct.pack('<I', len(frame)))
            hashes[i].update(frame)
            hashes[i].update(answer)
            at[i] += 1
            answers.extend(answer)
        require(offset == length, 'Trailing batch data')
        if not count:
            break
        replies.write(answers)
        replies.flush()
    require(len(seen) == n, 'Incomplete replay')
    return dict(games=n, steps=sum(d['steps'] for d in expected), rows=sum(at),
                passes=sum(d['passes'] for d in expected))


def replay(task):
    exe, label, raw, moves, audit = task
    config = json.loads(raw)
    choices = json.loads(moves)
    checked = json.loads(audit)['checked']
    require(config['games'] == len(choices) == 432 and config['parallel'] == 384
            and config['forced_passes'] and config['current_links'] and not config.get('structured_runs'),
            'Unexpected curve configuration')
    env = dict(os.environ, TRACE7_POLICY_THREADS='1')
    env.pop('TRACE7_WIRE_LISTS', None)
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder)/'deals.json'
        path.write_bytes(raw)
        with subprocess.Popen([exe, 'shadow-policy', path], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, env=env) as child:
            try:
                counts = check_frames(child.stdout, child.stdin, choices, checked, config['parallel'])
                require(child.wait(timeout=15) == 0 and not child.stdout.read(1), 'Unexpected simulator exit')
            except Exception as error:
                if child.poll() is None:
                    child.kill()
                raise ValueError(f'{label} {config["seed"]}: {error}') from error
    return dict(job=label, seed=config['seed'], **counts)


def _task(exe, name, stem, files):
    marker = json.loads(files[stem+'.ready.json'])
    parts = []
    for suffix in ('.json', '.choices.json', '.audit.json'):
        raw = files[stem+suffix]
        require(digest(raw) == marker['files'][suffix], 'Changed accepted tape')
        parts.append(raw)
    return (exe, name+'/'+stem, *parts)


def _receipt(attempt, spec, archive):
    """Bind one immutable snapshot to this attempt, even after the live file rotates."""
    import re
    lines = (attempt/'campaign.log').read_text().splitlines()
    require(len(lines) >= 3 and lines[0] == f'dual plan {spec.root} {spec.launch}'
            and lines[1].startswith('attempt ') and re.split(r'[/\\]', lines[1][8:])[-1] == attempt.name
            and not any(s.startswith(('dual plan ', 'attempt ')) for s in lines[2:]), 'Wrong campaign')
    matches = []
    for line in lines[2:]:
        fields = line.split()
        if len(fields) != 7 or fields[1:3] != ['backed', 'up'] or fields[5] != archive:
            continue
        name, generation, count = fields[0], int(fields[3]), int(fields[4])
        require(name in spec.seeds and generation > 0 and 0 < count <= 2 * spec.rounds,
                'Unrecognized intermediate backup')
        matches.append((name, generation, count))
    require(len(matches) == 1, 'Missing or ambiguous intermediate backup')
    return matches[0]


def snapshot_batch(attempt, exe, path):
    """Check one committed prefix. No terminal claims or panel measurements."""
    import curve_results as base
    import heads_replicates as heads
    import window_archive
    spec = base.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=spec)
    require(path.is_file() and not path.is_symlink(), 'Missing snapshot')
    with path.open('rb') as f:
        archive = file_digest(f, 'sha256').hexdigest()
    name, generation, count = _receipt(attempt, spec, archive)
    job, = (j for j in jobs if j['name'] == name)
    require('--window-curve' in job['args'], 'Expected a sparse checkpoint job')
    record = window_archive.validate(path, job, terminal=False)
    files, _ = heads.read_archive(path, job, archive, extended=True, curve=True)
    require(record['count'] == count and len(record['markers']) == count, 'Wrong backup count')
    if name == 'tail-b' and count >= 39:
        import tail_repair
        import tail_results
        repair = tail_repair.verify_archive(path, files)
        require(repair['marker_sha256'] == tail_results.REPAIRED_MARKER, 'Wrong repair marker')
    tasks = []
    for i in range(count):
        stem = f'lane{i%2}/{i//2:04d}'
        require(digest(files[stem+'.ready.json']) == record['markers'][stem], 'Changed update marker')
        tasks.append(_task(exe, name, stem, files))
    return tasks, {name: archive}, dict(job=name, generation=generation, updates=count)


def batches(attempt, exe):
    import curve_results as base
    import heads_replicates as heads
    import mix_results
    import ordered_curve_results
    import tail_results
    import soft_results
    import warm_results
    import window_results

    spec = base.study_for(attempt.parent)
    readers = {'cloud-curve-e398': base, 'cloud-ordered-curve-e428': ordered_curve_results,
              'cloud-window-e449': window_results, 'cloud-tail-e455': tail_results,
              'cloud-mix-e465': mix_results, 'cloud-warm-e475': warm_results,
              'cloud-soft-e484': soft_results}
    if spec.root == 'cloud-pairing-e494':
        import pairing_results
        readers[spec.root] = pairing_results
    if spec.root == 'cloud-order-e521':
        import order_results
        readers[spec.root] = order_results
    if spec.root == 'cloud-trace-e513':
        import trace_results
        readers[spec.root] = trace_results
    reader = readers[spec.root]
    devices = reader.report(attempt)['devices']
    jobs, _ = heads.plan(attempt.parent, study=spec)
    tasks = []
    for job, device in zip(jobs, devices, strict=True):
        name = job['name']
        require(name == device['job'], 'Changed job')
        files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, device['archive'], extended=True, curve=True)
        for lane in base.LANES:
            for i in range(spec.rounds):
                stem = f'{lane}/{i:04d}'
                tasks.append(_task(exe, name, stem, files))
        del files
    require(len(tasks) == 160, 'Missing updates')
    return tasks, {d['job']: d['archive'] for d in devices}


def verify(attempt, exe, expected, workers, snapshot=None):
    def check_binary():
        with exe.open('rb') as f:
            require(file_digest(f, 'sha256').hexdigest() == expected, 'Changed simulator')
    check_binary()
    if snapshot is None:
        tasks, archives = batches(attempt, exe)
        metadata = {}
    else:
        tasks, archives, info = snapshot_batch(attempt, exe, snapshot)
        metadata = dict(snapshot=info)
    check_binary()
    start = monotonic()
    totals = dict(games=0, steps=0, rows=0, passes=0)
    with ProcessPoolExecutor(workers) as pool:
        for row in pool.map(replay, tasks):
            print(json.dumps(row), flush=True)
            for k in totals:
                totals[k] += row[k]
    check_binary()
    require(totals['games'] == 432*len(tasks) and totals['rows'] + totals['passes'] == totals['steps'],
            'Incomplete aggregate')
    return dict(simulator=expected, archives=archives, seconds=monotonic()-start, **totals, **metadata)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--workers', type=int, default=6, choices=range(1, 33))
    parser.add_argument('--snapshot', type=Path)
    args = parser.parse_args()
    print(json.dumps(verify(args.attempt, args.exe.resolve(strict=True), args.sha256, args.workers, args.snapshot)))
