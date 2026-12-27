"""Time Rust and TS on identical audited decisions, with no inference in the loop."""
import argparse
import hashlib
import json
import os
from pathlib import Path
from struct import Struct, pack
import subprocess
import time

HEADER = Struct('<4I')
ROW = Struct('<2I')


def schedule(spec, trace, evidence):
    """Prepare the ordered response to every frame before timing either driver."""
    n = spec['games']
    if n != len(trace) or n != len(evidence) or spec['parallel'] < 1 or n < 1:
        raise ValueError('Incomplete schedule')
    for i, (choices, end) in enumerate(zip(trace, evidence)):
        if (end['deal'] != i or not choices or end['winner'] not in ('corp', 'runner')
                or (not spec['forced_passes'] and end['passes'])
                or len(choices) + end['passes'] != end['steps']):
            raise ValueError(f'Unexpected audited terminal at deal {i}')
    slots = [(i, 0) for i in range(min(n, spec['parallel']))]
    started, frames, done = len(slots), [], []
    while True:
        picks = [trace[i][k] for i, k in slots]
        answers = pack(f'<{len(picks)}I', *picks)
        terminal = []
        for i in done:
            r = evidence[i]
            terminal.extend((i, int(r['winner'] == 'runner'), r['steps']))
            if spec['forced_passes']:
                terminal.append(r['passes'])
        frames.append((slots, answers, len(done), pack(f'<{len(terminal)}I', *terminal)))
        if not slots:
            return frames
        following, done = [], []
        for i, k in slots:
            if k + 1 < len(trace[i]):
                following.append((i, k + 1))
            else:
                done.append(i)
                if started < n:
                    following.append((started, 0))
                    started += 1
        slots = following


def verify(body, slots, offset, answers, hashes):
    voluntary = 0
    for j, (i, _) in enumerate(slots):
        deal, words = ROW.unpack_from(body, offset)
        offset += ROW.size
        if deal != i or words < 52 or offset + 2*words > len(body):
            raise ValueError('Wrong slot or length')
        count = int.from_bytes(body[offset+2:offset+4], 'little')
        if int.from_bytes(answers[4*j:4*j+4], 'little') >= count:
            raise ValueError('Choice outside legal menu')
        voluntary += int(count > 1)
        hashes[i].update((words*2).to_bytes(4, 'little'))
        hashes[i].update(body[offset:offset + 2*words])
        hashes[i].update(answers[4*j:4*j+4])
        offset += 2*words
    if offset != len(body):
        raise ValueError('Extra row bytes')
    return voluntary


def replay(command, threads, spec, evidence, frames, counts, expected=None):
    """First replay checks each old digest. Timed ones check the whole byte stream."""
    hashes = [hashlib.sha256() for _ in evidence] if expected is None else None
    digest = hashlib.sha256()
    magic = 0x37545003 + 4*(spec.get('live_ice', False) + spec.get('subroutines', False) + spec.get('captions', False)) + 2*(threads > 0) + spec['forced_passes']
    env = dict(os.environ, TRACE7_POLICY_THREADS=str(threads)) if threads else None
    requests = sum(len(f[0]) for f in frames)
    sent = voluntary = 0
    warm = []
    start = time.perf_counter()
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env) as proc:
        try:
            for f, (slots, answers, count, ends) in enumerate(frames):
                head = proc.stdout.read(16)
                if len(head) != 16:
                    raise EOFError('Missing header')
                tag, size, n, done = HEADER.unpack(head)
                if (tag, n, done) != (magic, len(slots), count) or size > 2**29:
                    raise ValueError('Unexpected policy frame')
                buf = proc.stdout.read(size)
                if len(buf) != size or not buf.startswith(ends):
                    raise ValueError('Changed terminal or truncated frame')
                if n:
                    proc.stdin.write(answers)
                    proc.stdin.flush()
                digest.update(head[4:])
                digest.update(buf)
                if hashes:
                    counts.append(verify(memoryview(buf), slots, len(ends), answers, hashes))
                voluntary += counts[f]
                sent += n
                if requests <= sent * 10 <= 9*requests:
                    warm.append((time.perf_counter(), sent, voluntary))
            proc.stdin.close()
            if proc.stdout.read(1) or proc.wait() != 0:
                raise ValueError('Trailing bytes or driver failure')
        finally:
            if proc.poll() is None:
                proc.kill()
    elapsed = time.perf_counter() - start
    if hashes:
        for i, h in enumerate(hashes):
            if h.hexdigest() != evidence[i]['digest']:
                raise ValueError(f'Changed input or action at deal {i}')
    elif digest.hexdigest() != expected:
        raise ValueError('Changed frames or results')
    def rate(column):
        if len(warm) > 1:
            return round((warm[-1][column]-warm[0][column])/(warm[-1][0]-warm[0][0]), 1)

    return dict(sha256=digest.hexdigest(), seconds=round(elapsed, 5), frames=len(frames),
                games=len(evidence), games_s=round(len(evidence)/elapsed, 2),
                requests=requests, requests_s=round(requests/elapsed, 1), warm_requests_s=rate(1),
                decisions=voluntary, decisions_s=round(voluntary/elapsed, 1), warm_decisions_s=rate(2),
                steps=sum(r['steps'] for r in evidence), corp_wins=sum(r['winner']=='corp' for r in evidence))


def main(args):
    if args.bun and not Path(__file__).with_name('policy.ts').is_file():
        raise SystemExit('The TypeScript reference was retired. Use fc21b43f7 for reproduction or omit --bun.')
    file = args.workload
    spec = json.loads(file.read_bytes())
    evidence = json.loads(file.with_suffix('.audit.json').read_bytes())['checked']
    trace = json.loads(file.with_suffix('.choices.json').read_bytes())
    frames = schedule(spec, trace, evidence)
    if not args.threads or any(not 1 <= t <= 64 for t in args.threads) or args.repeat < 1:
        raise ValueError('Invalid repetitions or worker count')
    variants = [(t, [args.exe, 'shadow-policy', file]) for t in args.threads]
    if args.bun:
        variants.append((0, [args.bun, Path(__file__).with_name('policy.ts'), file]))
    counts = []
    expected = replay(variants[0][1], variants[0][0], spec, evidence, frames, counts)['sha256']
    for i in range(args.repeat):
        for workers, command in (reversed(variants) if i % 2 else variants):
            result = replay(command, workers, spec, evidence, frames, counts, expected)
            print(json.dumps(dict(iteration=i, runtime='rust' if workers else 'bun',
                                  threads=workers, **result)), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workload', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--bun', help='Also compare with the single-process TypeScript engine')
    parser.add_argument('--threads', nargs='+', type=int, default=[1])
    parser.add_argument('--repeat', type=int, default=3)
    main(parser.parse_args())
