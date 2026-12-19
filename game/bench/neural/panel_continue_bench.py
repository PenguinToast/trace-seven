"""CPU-only development panel A/B, with no result or cache files.

Run both sampled policies from scratch, then alternate warm, fixed-answer
replays of the same challenger games to isolate TS, binary IPC and hashing.
The latter timings exclude inference, process startup and control games.
"""
import argparse
from collections import Counter
from contextlib import contextmanager
from functools import wraps
from hashlib import sha256
import json
from pathlib import Path
from struct import pack
import sys
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from controls import runtime_identity
from model import checkpoint_profile, load, schema
from workers import WorkerPool, rollout


class Tape:
    """Bind every transmitted input and chosen index to its ordered worker batch."""

    def __init__(self):
        self.digest = sha256()
        self.rows = Counter()
        self.answers = []

    def receive(self, worker):
        reply = self.session.receive(worker)
        self.digest.update(pack('<II', worker, len(reply['batch'])))
        for item in reply['batch']:
            seat = item['pilot'] + '/' + item['side']
            self.rows[seat] += 1
            row = item['row']
            self.digest.update(pack('<II', item['i'], len(row)) + seat.encode() + b'\0')
            self.digest.update(row)
        return reply

    def send(self, worker, moves):
        self.answers.append((worker, moves))
        self.session.send(worker, moves)

    @property
    def remaining(self):
        return self.session.remaining

    def simulate(self):
        # arena.play checks the unwrapped simulator to validate the actual
        # compact pilot and to omit its profile from every control batch.
        @wraps(rollout)
        @contextmanager
        def capture(command, config, jobs, pool):
            self.spec = command, config, jobs
            with rollout(command, config, jobs, pool) as self.session:
                yield self
        return capture

    def replay(self, pool, fast):
        command, config, jobs = self.spec
        if fast:
            config = dict(config, fastContinues=True)
        copy = Tape()
        replies = iter(self.answers)
        results = [None] * len(jobs)
        start = perf_counter()
        with rollout(command, config, jobs, pool) as copy.session:
            while any(copy.remaining):
                for worker, count in enumerate(copy.remaining):
                    if not count:
                        continue
                    reply = copy.receive(worker)
                    for outcome in reply['results']:
                        results[outcome['i']] = outcome
                    if reply['batch']:
                        w, moves = next(replies)
                        if w != worker:
                            raise ValueError('Worker order changed')
                        copy.send(worker, moves)
        elapsed = perf_counter() - start
        self.verify(copy, results)
        return elapsed

    def verify(self, other, results):
        if self.answers != other.answers or self.digest.digest() != other.digest.digest() or self.results != results:
            raise ValueError('Changed actions, policy inputs or game outcomes')


def compare(args, networks, pool, opponent, control):
    pilot = 'hard' if control else 'net'
    jobs = [dict(index=i, corp=c, runner=r) for i in range(args.games)
            for c, r in ([(pilot, opponent)] if pilot == opponent else [(pilot, opponent), (opponent, pilot)])]
    config = dict(pool='dev', seed=args.deals, maxSteps=6000, workers=args.workers, parallel=args.parallel,
                  manual=True, version=2, binary=True, headless=True, temperature=.6, runtime=args.runtime)
    first, sampled = Tape(), []
    for tape in (first, Tape()):
        if tape is not first and not control:
            config['fastContinues'] = True
        start = perf_counter()
        tape.results, _ = play(config, jobs, networks, sample=True, pool=pool, simulator=tape.simulate())
        sampled.append(perf_counter() - start)
        if any(not r.get('winner') for r in tape.results):
            raise ValueError('Incomplete panel game')
        first.verify(tape, tape.results)
    report = dict(opponent=opponent, control=control, games=len(jobs), steps=sum(r['steps'] for r in first.results),
                  rows=first.rows, inputs=first.digest.hexdigest(), sampled_s=sampled,
                  actions=sha256(json.dumps(first.answers).encode()).hexdigest(),
                  outcomes=sha256(json.dumps(first.results, sort_keys=True).encode()).hexdigest())
    if not control:
        seconds = {'project': [], 'fast': []}
        for i in range(args.repeat):
            for mode in (('fast', 'project') if i % 2 else ('project', 'fast')):
                seconds[mode].append(first.replay(pool, mode == 'fast'))
        report['replay_s'] = seconds
    print(json.dumps(report), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--past', type=Path, required=True)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--deals', required=True)
    parser.add_argument('--games', type=positive, default=2)
    parser.add_argument('--parallel', type=positive, default=144)
    parser.add_argument('--workers', type=positive, default=1)
    parser.add_argument('--repeat', type=positive, default=2)
    options = ['guarded', 'past', 'medium', 'hard']
    parser.add_argument('--opponents', choices=options, nargs='+', default=options)
    args = parser.parse_args()
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(1)
    torch.manual_seed(17)
    torch.set_float32_matmul_precision('high')
    spec = schema(2, args.runtime)
    profile = checkpoint_profile(args.checkpoint)
    if not profile or not profile.endswith('-pass'):
        raise ValueError('Expected a compact-pass challenger')
    networks = dict(net=load(args.checkpoint, dict(spec, profile=profile), 'cpu')[0],
                    past=load(args.past, spec, 'cpu')[0])
    print(json.dumps(dict(deals=args.deals, games=args.games, workers=args.workers, parallel=args.parallel,
                          profile=profile, torch=torch.__version__, runtime=runtime_identity(args.runtime),
                          net_sha256=sha256(args.checkpoint.read_bytes()).hexdigest(),
                          past_sha256=sha256(args.past.read_bytes()).hexdigest())), flush=True)
    with WorkerPool() as pool:
        for opponent in args.opponents:
            compare(args, networks, pool, opponent, True)
            compare(args, networks, pool, opponent, False)


if __name__ == '__main__':
    main()
