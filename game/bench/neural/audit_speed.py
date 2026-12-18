"""Compare restarting and reusing referee processes on accepted trajectories."""
import argparse
import json
from pathlib import Path
from time import perf_counter

from native_audit import AuditWorkers, StreamAudit


def measure(path, runtime, workers, session):
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    reference = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in reference]
    digests = [r['digest'] for r in reference]
    started = perf_counter()
    with StreamAudit(path, runtime, workers, session=session) as audit:
        ready = perf_counter()
        for i, seq in enumerate(choices):
            audit.submit(i, seq)
        rows = audit.finish(results, choices, digests)
    elapsed = perf_counter() - started
    if rows != reference:
        raise ValueError('Different evidence from archived run')
    return dict(path=str(path), persistent=session is not None, seconds=elapsed, start_s=ready-started,
                games=len(rows), steps=sum(r['steps'] for r in rows), choices=sum(map(len, choices)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('rounds', type=Path, nargs='+')
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--workers', type=int, default=6)
    args = parser.parse_args()
    # The first pair includes both process launches. Alternate trial order
    # after it. The benchmark submits all transcripts immediately, so none
    # of the measured referee time overlaps simulation or learning.
    with AuditWorkers() as session:
        for i, path in enumerate(args.rounds):
            for pool in ((session, None) if i % 2 else (None, session)):
                print(json.dumps(measure(path, args.runtime, args.workers, pool)), flush=True)


if __name__ == '__main__':
    main()
