"""Compare Node and Bun on one headless simulator worker without PyTorch.

Cold includes process startup, all games and shutdown. Warm counts work after
the batch completing the burn-in, through the last reply. Parallel games can
straddle that boundary. Use --parallel 1 for an exact split between games.
Both timings include protocol traffic and Python's deterministic menu script.
--compare-prefix alternates complete v2 frames and registration reuse in
one persistent process per runtime. Compare the warm sections in this mode.
"""
import argparse
import base64
from collections import Counter
from contextlib import nullcontext
import hashlib
import json
from pathlib import Path
import statistics
import struct
import subprocess
import sys
import threading
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wire import read_reply
from collect import require_script

SIM = str(Path(__file__).with_name('sim.ts'))
SIDES = ('corp', 'runner')


def protocol_digest():
    digest = hashlib.sha256()
    for name in ('runtime_bench.py', 'sim.ts', 'wire.py', 'wire.ts', 'encode.ts', 'encode2.ts'):
        digest.update(Path(__file__).with_name(name).read_bytes().replace(b'\r\n', b'\n'))
    return digest.hexdigest()


def report(**data):
    print(json.dumps(data, allow_nan=False), flush=True)


def rates(counts, seconds, client):
    return dict(seconds=round(seconds, 5), client_seconds=round(client, 5), **counts,
                **{key + '_per_second': round(counts[key] / seconds, 2)
                   for key in ('games', 'steps', 'choices')})


class Meter:
    """Count the actual framed bytes, including result metadata and targets."""

    def __init__(self, stream):
        self.stream = stream
        self.size = 0

    def read(self, n):
        part = self.stream.read(n)
        self.size += len(part)
        return part


def run(command, args, dims, proc=None, prefix=False):
    total = args.warmup + args.games
    config = dict(seed=args.seed, version=args.schema, pool=args.pool, parallel=args.parallel,
                  maxSteps=args.max_steps, manual=args.manual, selective=args.selective, binary=args.binary,
                  headless=args.headless,
                  supervise=args.supervise, jobs=[dict(index=args.start+i, corp='net', runner='net')
                                                 for i in range(total)])
    persistent = proc is not None
    if persistent:
        config.update(persistent=True, registrationPrefix=prefix)
    prefixes = {} if prefix else None
    hashes = {name: hashlib.sha256() for name in ('observations', 'menus', 'answers', 'outcomes')}
    # Simulate a reproducible policy whose only input is the ordered menu,
    # the seat and an independent counter on this deal.
    key = hashlib.sha256(args.seed.encode()).digest()
    visits = [[0, 0] for _ in range(total)]
    done, finishes = set(), Counter()
    counts = Counter(games=0, steps=0, choices=0)
    client = 0.
    warm = first = None
    start = perf_counter()
    with (nullcontext(proc) if persistent else
          subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=1 << 20)) as proc:
        stream = Meter(proc.stdout) if persistent else proc.stdout
        timer = threading.Timer(args.timeout, proc.kill)
        timer.start()
        try:
            proc.stdin.write(json.dumps(config).encode() + b'\n')
            proc.stdin.flush()
            while len(done) < total:
                message = read_reply(stream, args.binary, prefixes)
                if persistent:
                    counts['reply_bytes'] = stream.size
                received = perf_counter()
                if first is None:
                    first = received
                if message is None:
                    raise RuntimeError(f'{command[0]} stopped after {len(done)}/{total} games, '
                                       f'elapsed {received-start:.2f}s, timeout {args.timeout}s')
                answers = []
                for item in message['batch']:
                    i = item['i']
                    side = SIDES.index(item['side'])
                    raw = item['row'] if args.binary else base64.b64decode(item['row'], validate=True)
                    board, n, answer, reward, seat = struct.unpack_from('<5h', raw)
                    at = 2 * (4 + dims['state'] + board * dims['board'])
                    width = 2 * dims['actions']
                    end = at + n * width
                    if (i in done or not 0 <= i < total or seat != side or n <= 0 or board <= 0
                            or answer != -1 or reward or len(raw) != end + 2*board
                            or raw[end:] != b'\xff\xff' * board):
                        raise ValueError(f'Invalid live observation at job {i}')
                    token = struct.pack('<QIBH', args.start+i, visits[i][side], side, n)
                    visits[i][side] += 1
                    menu = raw[at:end]
                    roll = hashlib.blake2b(token + menu, key=key, digest_size=8).digest()
                    pick = int.from_bytes(roll, 'little') % n
                    answers.append(pick)
                    hashes['observations'].update(token + raw)
                    hashes['menus'].update(token + menu)
                    hashes['answers'].update(token + struct.pack('<H', pick) + menu[pick*width:(pick+1)*width])
                    counts['steps'] += 1
                    counts['choices'] += n > 1
                for result in message['results']:
                    i = result['i']
                    if (i in done or result.get('winner') not in SIDES or result['steps'] != sum(visits[i])):
                        raise ValueError(f'Stalled or inconsistent result at job {i}')
                    if args.binary and 'targets' in result:
                        # Hash the same canonical metadata under both transports.
                        result['targets'] = {s: base64.b64encode(v).decode() for s, v in result['targets'].items()}
                    hashes['outcomes'].update(json.dumps(result, sort_keys=True).encode())
                    finishes[result['winner'] + '/' + result['reason']] += 1
                    counts['games'] += 1
                    done.add(i)
                client += perf_counter() - received
                if warm is None and len(done) >= args.warmup:
                    warm = perf_counter(), counts.copy(), client
                if answers:
                    proc.stdin.write(json.dumps(answers).encode() + b'\n')
                    proc.stdin.flush()
            finish = perf_counter()
            if prefixes:
                raise ValueError('Registration cache outlived a game')
            if not persistent:
                proc.stdin.close()
                if proc.wait():
                    raise subprocess.CalledProcessError(proc.returncode, command)
            stop = perf_counter()
        except BaseException:
            proc.kill()
            raise
        finally:
            timer.cancel()
    boundary, skipped, overhead = warm
    if skipped['games'] == total:
        raise ValueError('Increase --games or decrease --parallel to leave a warm sample')
    signature = {k: h.hexdigest() for k, h in hashes.items()}
    return dict(first_reply_seconds=round(first-start, 5), cold=rates(counts, stop-start, client),
                warm=rates(counts-skipped, finish-boundary, client-overhead),
                finishes=dict(finishes), sha256=signature)


def compare_prefix(commands, args, dims, source):
    baseline, summary = None, {}
    for name, command in commands.items():
        times = {False: [], True: []}
        sizes = {}
        with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=1 << 20) as proc:
            for trial in range(args.repeat):
                for prefix in ((True, False) if trial % 2 else (False, True)):
                    result = run(command, args, dims, proc, prefix)
                    sizes[prefix] = result['cold']['reply_bytes']
                    times[prefix].append(result['warm']['seconds'])
                    report(runtime=name, trial=trial+1, registration_prefix=prefix, **result)
                    if source != protocol_digest():
                        raise ValueError('Protocol changed during benchmark')
                    if baseline is None:
                        baseline = result['sha256']
                    wrong = [k for k, value in baseline.items() if value != result['sha256'][k]]
                    if wrong:
                        raise ValueError(f"{name} trial {trial+1} differs in {', '.join(wrong)}")
            proc.stdin.close()
            if proc.wait(timeout=args.timeout):
                raise subprocess.CalledProcessError(proc.returncode, command)
        plain, cached = (statistics.median(times[v]) for v in (False, True))
        summary[name] = dict(full_warm_seconds=plain, prefix_warm_seconds=cached,
                             speedup=round(plain / cached, 4),
                             full_bytes=sizes[False], prefix_bytes=sizes[True])
    report(prefix_parity=True, cross_runtime_parity=True if not args.only else None, median=summary)


def main(args):
    require_script(SIM)
    commands = {'node': [args.node, '--experimental-strip-types', SIM],
                'bun': [args.bun, '--no-env-file', '--no-install', SIM]}
    if args.only:
        commands = {args.only: commands[args.only]}
    source = protocol_digest()
    report(config=vars(args), protocol_sha256=source)
    schema = None
    for name, command in commands.items():
        version = subprocess.check_output([command[0], '--version'], timeout=args.timeout).decode().strip()
        raw = subprocess.check_output([*command, 'schema', str(args.schema)], timeout=args.timeout)
        report(runtime=name, version=version, schema_sha256=hashlib.sha256(raw).hexdigest())
        if schema is None:
            schema = raw
        elif raw != schema:
            raise ValueError('Simulator schema bytes differ')
    dims = json.loads(schema)['dimensions']
    if args.compare_prefix:
        return compare_prefix(commands, args, dims, source)
    baseline = None
    times = {name: {'cold': [], 'warm': []} for name in commands}
    for trial in range(args.repeat):
        for name in list(commands)[::(-1 if trial % 2 else 1)]:
            result = run(commands[name], args, dims)
            report(runtime=name, trial=trial+1, **result)
            if source != protocol_digest():
                raise ValueError('Protocol changed during benchmark. Repeat on a stable checkout.')
            if baseline is None:
                baseline = result['sha256']
            mismatches = [k for k, v in baseline.items() if result['sha256'][k] != v]
            if mismatches:
                raise ValueError(f"{name} trial {trial+1} differs in {', '.join(mismatches)}")
            for phase in times[name]:
                times[name][phase].append(result[phase]['seconds'])
    medians = {name: {phase: statistics.median(v) for phase, v in samples.items()}
               for name, samples in times.items()}
    speedup = None if args.only else {phase: round(medians['node'][phase] / medians['bun'][phase], 3)
                                      for phase in ('cold', 'warm')}
    report(cross_runtime_parity=True if not args.only else None, median_seconds=medians,
           bun_speedup=speedup)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--node', default='node')
    parser.add_argument('--bun', default='bun')
    parser.add_argument('--only', choices=['node', 'bun'], help='smoke-test one runtime')
    parser.add_argument('--pool', choices=['standard', 'varied', 'starter', 'open'], default='varied')
    parser.add_argument('--schema', type=int, choices=[1, 2], default=2)
    parser.add_argument('--seed', default='runtime-bench')
    parser.add_argument('--start', type=int, default=0)
    parser.add_argument('--games', type=int, default=64, help='games in addition to warmup')
    parser.add_argument('--warmup', type=int, default=16)
    parser.add_argument('--parallel', type=int, default=8)
    parser.add_argument('--repeat', type=int, default=1)
    parser.add_argument('--max-steps', type=int, default=3000)
    parser.add_argument('--timeout', type=int, default=120, help='seconds per process')
    parser.add_argument('--manual', action='store_true')
    parser.add_argument('--headless', action='store_true', help='skip unavailable action explanations and stat deltas')
    parser.add_argument('--binary', action='store_true', help='use binary reply frames')
    parser.add_argument('--compare-prefix', action='store_true',
                        help='compare NRW1/NRW2 in persistent workers, reversing order each repetition')
    parser.add_argument('--selective', action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument('--supervise', action=argparse.BooleanOptionalAction, default=True)
    args = parser.parse_args()
    if args.compare_prefix and (not args.binary or args.schema != 2):
        parser.error('--compare-prefix requires --binary and --schema 2')
    if (args.start < 0 or min(args.games, args.warmup, args.parallel, args.repeat,
                              args.max_steps, args.timeout) < 1):
        parser.error('Use positive counts and a nonnegative start index')
    try:
        main(args)
    except (RuntimeError, ValueError, OSError, EOFError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
