"""E850. Replay a replacement Rust actor against accepted E844 seat observations.

From game/ on Ubuntu 24.04 use python3 -IB bench/neural/actor_promotion.py
ATTEMPT --receipts .neural/replay-e850/verified. Rerun on later publications
to check only new or changed commitments. Never extract a model, execute code
from a backup or substitute provisional choices for accepted decisions.
"""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_replay
from dual_report import digest, require
import published_window
import stream_plan


EXE = Path('.neural/linux-e850/trace7-sim')
PIN = '03165bdaa6427e7a51180549d5147eddcfec22c9ca6c46edcf587e37b8cfe0ab'
FIELDS = ('games', 'steps', 'rows', 'passes', 'corp', 'runner', 'recovered')


def pinned(binary, pin):
    with binary.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == pin, 'Unexpected simulator')


def identity(pin):
    """Bind reusable local proofs to the full tape checker and binary."""
    h = sha256(pin.encode())
    for source in (__file__, curve_replay.__file__):
        h.update(Path(source).read_bytes().replace(b'\r\n', b'\n'))
    return h.hexdigest()


def inputs(job, stem, marker, files, expected):
    lane, number = stem.split('/')
    raw = files[stem+'.ready.json']
    require(digest(raw) == marker, 'Changed update marker')
    record = json.loads(raw)
    stream_plan.CROSSOVER.verify_marker(record, job, lane, int(number))
    _, _, data, moves, evidence = curve_replay._task(None, job, stem, files)
    work, choices, audit = map(json.loads, (data, moves, evidence))
    require(work == dict(expected, parallel=384, forced_passes=True, live_ice=True, subroutines=True,
                         captions=True, access_links=True, current_links=True, run_history=True,
                         mode='policy', warmup=0), 'Different registrations, randomness or timing')
    checked = audit['checked']
    require(work['games'] == len(work['pairs']) == len(choices) == len(checked) == 432
            and record['log'][0]['streamed'] is True and record['log'][0]['verified'] == 432
            and record['log'][0]['replayed'] == audit['replayed'], 'Incomplete accepted update')
    for i, (row, trace) in enumerate(zip(checked, choices, strict=True)):
        require(row['deal'] == i and row['winner'] in ('corp', 'runner')
                and len(trace) > 0 and row['steps'] == len(trace)+row['passes']
                and row['passes'] >= 0 and len(row['digest']) == 64, 'Malformed TS verdict')
    counts = dict(games=len(checked), steps=sum(r['steps'] for r in checked),
                  rows=sum(map(len, choices)), passes=sum(r['passes'] for r in checked),
                  recovered=len(audit['replayed']),
                  **{s: sum(r['winner'] == s for r in checked) for s in ('corp', 'runner')})
    return data, choices, checked, counts


def replay(binary, data, choices, checked):
    # One Python verifier and at most two Rust threads. The only temporary
    # file is the current round's registered lists, normally under 500 KiB.
    env = dict(os.environ, TRACE7_POLICY_THREADS='2')
    env.pop('TRACE7_WIRE_LISTS', None)
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'round.json'
        work.write_bytes(data)
        with subprocess.Popen([binary, 'shadow-policy', work], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, env=env) as child:
            try:
                counts = curve_replay.check_frames(child.stdout, child.stdin, choices, checked, 384)
                require(child.wait(timeout=15) == 0 and not child.stdout.read(1), 'Unexpected simulator exit')
            except BaseException:
                if child.poll() is None:
                    child.kill()
                raise
    return counts


def verify_one(binary, pin, receipt, record, data, choices, checked):
    # A later sparse backup may have rotated the model and retained the
    # identical ready marker. The archive itself is always reauthenticated.
    if receipt.exists():
        require(not receipt.is_symlink() and receipt.read_bytes() == record, 'Changed replay proof')
        return False
    pinned(binary, pin)
    actual = replay(binary, data, choices, checked)
    counts = json.loads(record)['counts']
    require(actual == {k: counts[k] for k in ('games', 'steps', 'rows', 'passes')},
            'Wrong replay counts')
    pinned(binary, pin)
    with receipt.open('xb') as f:
        f.write(record)
    return True


def verify_job(attempt, job, binary, pin, receipts):
    files, window, archive = published_window.read(attempt, job)
    name = job['name']
    require(window['initial'] == stream_plan.PARENTS[name] and 0 < window['count'] <= 80,
            'Changed parent or count')
    cursor = identity(pin)
    totals = dict.fromkeys(FIELDS, 0)
    cards = set()
    new = 0
    started = monotonic()
    for slot in (0, 1):
        lane = f'lane{slot}'
        workload = files.pop(lane+'-workload.json')
        require(digest(workload) == stream_plan.WORKLOADS[f'{name}-{slot}'], 'Wrong lane schedule')
        rounds = json.loads(workload)['rounds']
        del workload
        for i in range(slot, window['count'], 2):
            stem = f'{lane}/{i//2:04d}'
            marker = window['markers'][stem]
            schedule = rounds[i//2]
            data, choices, checked, counts = inputs(name, stem, marker, files, schedule)
            proof = dict(job=name, stem=stem, marker=marker, actor=pin, verifier=cursor, counts=counts)
            record = json.dumps(proof, sort_keys=True, separators=(',', ':')).encode()
            receipt = receipts/(digest(record)+'.json')
            try:
                fresh = verify_one(binary, pin, receipt, record, data, choices, checked)
            except Exception as exc:
                raise ValueError(f'{name}/{stem} {schedule["seed"]}: {exc}') from exc
            new += int(fresh)
            for pair in schedule['pairs']:
                for deck in pair:
                    cards.add(deck['identity'])
                    cards.update(deck['cards'])
            for k in totals:
                totals[k] += counts[k]
            if fresh:
                print(json.dumps(dict(job=name, stem=stem, games=totals['games'], new_updates=new,
                                      elapsed_s=round(monotonic()-started, 2))), flush=True)
        del rounds
    require(totals['games'] == 432*window['count'] and totals['corp']+totals['runner'] == totals['games']
            and totals['steps'] == totals['passes']+totals['rows'] and cursor == identity(pin),
            'Incomplete or inconsistent verification')
    catalog = {c['id'] for c in json.loads(Path('data/cards.json').read_bytes())}
    return dict(job=name, archive=archive, terminal=window['terminal'], updates=window['count'],
                new_updates=new, prints=len(cards), full_catalog=cards == catalog, verifier=cursor, **totals)


def verify(attempt, receipts, binary=EXE, pin=PIN):
    require(attempt.resolve().parent == stream_plan.TARGET.resolve() and
            Path('.neural').resolve() in receipts.resolve().parents, 'Use E844 and private local evidence')
    pinned(binary, pin)
    receipts.mkdir(parents=True, exist_ok=True)
    results = []
    for job in stream_plan.jobs():
        result = verify_job(attempt, job, binary, pin, receipts)
        print(json.dumps(result), flush=True)
        results.append(result)
    pinned(binary, pin)
    return dict(simulator=pin, streams=results, **{k: sum(r[k] for r in results) for k in FIELDS})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--receipts', type=Path, required=True)
    parser.add_argument('--exe', type=Path, default=EXE)
    parser.add_argument('--sha256', default=PIN)
    args = parser.parse_args()
    os.nice(8)
    print(json.dumps(verify(args.attempt, args.receipts, args.exe, args.sha256)), flush=True)
