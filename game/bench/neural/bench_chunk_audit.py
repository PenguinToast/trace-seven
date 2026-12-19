"""Replay fixed Rust tapes into real referee processes at a synthetic actor rate."""
import argparse
from contextlib import ExitStack
import hashlib
from heapq import heapreplace
import json
from pathlib import Path
import sys
from time import perf_counter, sleep

sys.path.insert(0, str(Path(__file__).resolve().parent))
from native_audit import AuditWorkers, ChunkAudit, StreamAudit, staggered_offsets


def dispatch(choices, parallel, chunk, *, staggered=False):
    """Reconstruct refills in slot order. A terminal is known only after the move."""
    if staggered and chunk != 128:
        raise ValueError('Staggered prefixes require chunk size 128')
    slots = [(0, i) for i in range(min(parallel, len(choices)))]
    packets = []
    for deal, trace in enumerate(choices):
        start, slot = slots[0]
        end = start + len(trace)
        heapreplace(slots, (end, slot))
        if staggered:
            packets.extend((start + k, False, deal, k) for k in staggered_offsets(deal) if k <= len(trace))
        elif chunk:
            packets.extend((start + k, False, deal, k) for k in range(chunk, len(trace)+1, chunk))
        packets.append((end, True, deal, len(trace)))
    # One voluntary choice per occupied slot per tick, no automatic passes.
    return [(sum(min(tick, stop) for stop, _ in slots), complete, deal, n)
            for tick, complete, deal, n in sorted(packets)]


def replay(file, runtime, workers, session, chunk, rate, *, staggered=False):
    source = hashlib.sha256()
    def read(path):
        data = path.read_bytes()
        source.update(data + b'\0')
        return json.loads(data)

    spec = read(file)
    choices = read(file.with_suffix('.choices.json'))
    report = read(file.with_suffix('.audit.json'))
    checked = report['checked']
    if (report['replayed'] or report['disputed'] or 'ordinals' in spec or spec['mode'] != 'policy'
            or not len(choices) == len(checked) == spec['games'] or spec['parallel'] < 1
            or any(r['deal'] != i or len(choices[i]) + r['passes'] != r['steps']
                   for i, r in enumerate(checked))):
        raise ValueError('Expected an unrepaired full policy round')
    results = [dict(i=i, winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for i, r in enumerate(checked)]
    digests = [r['digest'] for r in checked]
    packets = dispatch(choices, spec['parallel'], chunk, staggered=staggered)
    before = perf_counter()
    opts = dict(session=session, report_mismatch=True)
    if staggered:
        opts['staggered'] = True
    referee = (ChunkAudit(file, runtime, workers, chunk_size=chunk, **opts) if chunk else
               StreamAudit(file, runtime, workers, **opts))

    def reject(_):
        raise ValueError('Unexpected disagreement on a previously verified round')

    with referee as audit:
        start = perf_counter()
        for rows, complete, deal, n in packets:
            remaining = rows/rate - (perf_counter()-start) if rate else 0
            if remaining > 0:
                sleep(remaining)
            if complete:
                audit.submit(deal, choices[deal])
            else:
                audit.progress(deal, choices[deal][:n])
        sent = perf_counter()
        if audit.finish(results, choices, digests, repair=reject) != checked:
            raise ValueError('Receipt drift')
    end = perf_counter()
    counts = {}
    sent_packets = len(packets)
    if staggered:
        offered, accepted = audit.staggered_offered, audit.staggered_sent
        if (type(offered) is not int or type(accepted) is not int
                or not 0 <= accepted <= offered == len(packets) - len(choices)):
            raise ValueError('Invalid staggered prefix counts')
        counts = dict(staggered_offered=offered, staggered_sent=accepted)
        sent_packets = len(choices) + accepted
    return dict(source=source.hexdigest(), chunk=chunk, games=len(results), rows=rows,
                packets=sent_packets, open_s=start-before, paced_s=rows/rate if rate else 0,
                submit_s=sent-start, drain_s=end-sent, replay_s=end-start, **counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('files', nargs='+', type=Path)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--workers', type=int, default=4)
    parser.add_argument('--chunk', type=int, default=128)
    parser.add_argument('--staggered', action='store_true',
                        help='Also try two optional staggered prefixes per game (requires --chunk 128)')
    parser.add_argument('--rate', type=int, default=12000, help='Choices/s after warmup, 0 runs unpaced')
    args = parser.parse_args()
    if args.rate < 0 or args.chunk < 1 or args.workers < 1:
        parser.error('Expected positive worker and chunk counts and a nonnegative rate')
    if args.staggered and args.chunk != 128:
        parser.error('--staggered requires --chunk 128')
    with ExitStack() as stack:
        modes = ['whole', 'fixed']
        if args.staggered:
            modes.append('staggered')
        pools = {mode: stack.enter_context(AuditWorkers()) for mode in modes}
        for j, file in enumerate([args.files[0], *args.files]):
            sources = set()
            for mode in modes:
                row = replay(file, args.runtime, args.workers, pools[mode],
                             0 if mode == 'whole' else args.chunk, args.rate if j else 0,
                             staggered=mode == 'staggered')
                if args.staggered:
                    row['mode'] = mode
                sources.add(row['source'])
                print(json.dumps(dict(round=j, warmup=not j, workers=args.workers, **row)), flush=True)
            if len(sources) != 1:
                raise ValueError('Source changed between runs')
            modes.append(modes.pop(0))  # Reverse pairs, rotate triples.


if __name__ == '__main__':
    main()
