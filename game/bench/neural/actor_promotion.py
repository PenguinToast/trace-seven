"""Replay a replacement Rust actor against accepted E844, E849, E851, E859 or E900 observations.

From game/ on Ubuntu 24.04 use python3 -IB bench/neural/actor_promotion.py
ATTEMPT --receipts .neural/replay-e850/verified. Rerun on later publications
to check only new or changed commitments. Never extract a model, execute code
from a backup or substitute provisional choices for accepted decisions.
--workers N checks at most N complete updates in flight (two Rust threads each).
"""
import argparse
from collections import deque
from concurrent.futures import ProcessPoolExecutor
from contextlib import nullcontext
from hashlib import file_digest, sha256
import json
from multiprocessing import get_context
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


def inputs(job, stem, marker, files, expected, *, gates=stream_plan.CROSSOVER):
    lane, number = stem.split('/')
    raw = files[stem+'.ready.json']
    require(digest(raw) == marker, 'Changed update marker')
    record = json.loads(raw)
    gates.verify_marker(record, job, lane, int(number))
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


def verify_job(attempt, job, binary, pin, receipts, *, plan, circuit=None, pool=None, workers=1):
    files, window, archive = published_window.read(attempt, job)
    name = job['name']
    if circuit is not None:
        reader, course, scripts = circuit
        # Bind both independent parent hashes, the alternating prefix and the
        # assigned training recipe. The manifest alone only names lane zero.
        reader._review(files, window, job, course, scripts)
        gates = reader.worker.CROSSOVER
    else:
        require(window['initial'] == plan.PARENTS[name] and 0 < window['count'] <= 2*plan.ROUNDS,
                'Changed parent or count')
        gates = plan.CROSSOVER
    cursor = identity(pin)
    totals = dict.fromkeys(FIELDS, 0)
    cards = set()
    new = 0
    started = monotonic()
    waiting = deque()

    def finish():
        nonlocal new
        stem, seed, counts, future = waiting.popleft()
        try:
            fresh = future.result() if pool is not None else verify_one(*future)
        except Exception as exc:
            raise ValueError(f'{name}/{stem} {seed}: {exc}') from exc
        new += int(fresh)
        for k in totals:
            totals[k] += counts[k]
        if fresh:
            print(json.dumps(dict(job=name, stem=stem, games=totals['games'], new_updates=new,
                                  elapsed_s=round(monotonic()-started, 2))), flush=True)

    for slot in (0, 1):
        lane = f'lane{slot}'
        workload = files.pop(lane+'-workload.json')
        require(digest(workload) == plan.WORKLOADS[f'{name}-{slot}'], 'Wrong lane schedule')
        rounds = json.loads(workload)['rounds']
        del workload
        for i in range(slot, window['count'], 2):
            stem = f'{lane}/{i//2:04d}'
            marker = window['markers'][stem]
            schedule = rounds[i//2]
            data, choices, checked, counts = inputs(name, stem, marker, files, schedule, gates=gates)
            proof = dict(job=name, stem=stem, marker=marker, actor=pin, verifier=cursor, counts=counts)
            record = json.dumps(proof, sort_keys=True, separators=(',', ':')).encode()
            receipt = receipts/(digest(record)+'.json')
            args = binary, pin, receipt, record, data, choices, checked
            future = pool.submit(verify_one, *args) if pool is not None else args
            waiting.append((stem, schedule['seed'], counts, future))
            if len(waiting) == workers:
                finish()
            for pair in schedule['pairs']:
                for deck in pair:
                    cards.add(deck['identity'])
                    cards.update(deck['cards'])
        del rounds
    while waiting:
        finish()
    require(totals['games'] == 432*window['count'] and totals['corp']+totals['runner'] == totals['games']
            and totals['steps'] == totals['passes']+totals['rows'] and cursor == identity(pin),
            'Incomplete or inconsistent verification')
    catalog = {c['id'] for c in json.loads(Path('data/cards.json').read_bytes())}
    return dict(job=name, archive=archive, terminal=window['terminal'], updates=window['count'],
                new_updates=new, prints=len(cards), full_catalog=cards == catalog, verifier=cursor, **totals)


def verify(attempt, receipts, binary=EXE, pin=PIN, *, workers=1):
    import circuit_plan
    import frontier_plan
    import relay_plan
    import stride_plan
    root = attempt.resolve(strict=True).parent
    require(1 <= workers <= 4, 'Invalid replay concurrency')
    require(Path('.neural').resolve() in receipts.resolve().parents, 'Use private local evidence')
    plans = {p.TARGET.resolve(): p for p in (stream_plan, frontier_plan, circuit_plan, relay_plan, stride_plan)}
    require(root in plans, 'Expected a published E844, E849, E851, E859 or E900 attempt')
    plan, circuit = plans[root], None
    if plan in (circuit_plan, relay_plan, stride_plan):
        import circuit_results
        import relay_results
        import stride_results
        reader = {circuit_plan: circuit_results, relay_plan: relay_results, stride_plan: stride_results}[plan]
        jobs, course, scripts = reader._inputs(attempt)
        circuit = reader, course, scripts
    else:
        jobs = plan.jobs()
    pinned(binary, pin)
    receipts.mkdir(parents=True, exist_ok=True)
    results = []
    executor = (ProcessPoolExecutor(workers, mp_context=get_context('spawn'))
                if workers > 1 else nullcontext())
    with executor as pool:
        for job in jobs:
            result = verify_job(attempt, job, binary, pin, receipts, plan=plan, circuit=circuit,
                                pool=pool, workers=workers)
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
    parser.add_argument('--workers', type=int, default=1, choices=range(1, 5))
    args = parser.parse_args()
    if hasattr(os, 'nice'):
        os.nice(8)
    print(json.dumps(verify(args.attempt, args.receipts, args.exe, args.sha256,
                            workers=args.workers)), flush=True)
