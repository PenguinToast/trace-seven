"""Two independent Rust pipes for one provisional, audited PPO rollout.

The replay protocol supplies *seeds* only. The actor still samples every move
live. Both referee verification and any TS recovery use the original schedule.
"""
from contextlib import contextmanager, ExitStack, suppress
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from native import Driver, Manual, POLICY_LIMIT, SEATS


class _Rollout:
    def __init__(self, shards):
        self.shards = shards
        self.remaining = [d.remaining[0] for d in shards]
        self.offset = (0, self.remaining[0])
        self.defer_hashes = shards[0].defer_hashes
        self.latest = None

    def _driver(self, w):
        if type(w) is not int or w not in (0, 1):
            raise ValueError('Unknown manual cohort')
        return self.shards[w]

    def receive(self, w):
        driver = self._driver(w)
        reply = driver.receive(0)
        self.remaining[w] = driver.remaining[0]
        self.latest = driver
        # Driver's own pending answers and digest work retain shard-local IDs.
        # Refill order is local too. Do not use slot numbers as global IDs.
        if w:
            for group in (reply['batch'], reply['results']):
                for item in group:
                    item['i'] += self.offset[w]
        return reply

    def drain_hashes(self):
        if self.latest is not None:
            self.latest.drain_hashes()

    def send(self, w, answers):
        # Driver also drains its own deferred observation hashes if necessary,
        # even if the other shard has since produced a new frame.
        self._driver(w).send(0, answers)


def _stop(proc):
    if proc.poll() is None:
        with suppress(ProcessLookupError):
            proc.kill()


class Cohorts(Manual):
    """Split one round evenly. Per-deal seeds and audit IDs stay global."""

    def __init__(self, file, exe, *, audit=None, defer_hashes=False):
        super().__init__(file, exe, shadow=True, audit=audit, defer_hashes=defer_hashes, save_failure=True)
        spec = self.spec
        n, width, pairs, seed = (spec.get(k) for k in ('games', 'parallel', 'pairs', 'seed'))
        if (type(n) is not int or not 0 < n <= 0xffffffff or n % 2
                or type(width) is not int or not 0 < width <= min(n, 65536) or width % 2
                or not isinstance(pairs, list) or not pairs
                or any(not isinstance(pair, list) or len(pair) != 2 for pair in pairs)
                or not isinstance(seed, str) or not seed.strip() or seed == 'frozen-replay'
                or any(k in spec for k in ('seeds', 'ordinals', 'replay_seeds', 'replaySeeds'))
                or type(spec.get('forced_passes')) is not bool or spec.get('mode') != 'policy'
                or type(spec.get('warmup')) is not int or spec['warmup'] != 0):
            raise ValueError('Expected one policy rollout with even games and parallel slots')

    def _launch(self, stack, folder, jobs, start, env):
        spec = self.spec
        ids = range(start, start + len(jobs))
        pairs = spec['pairs']
        part = dict(spec, seed='frozen-replay', games=len(jobs), parallel=spec['parallel']//2,
                    pairs=[pairs[i % len(pairs)] for i in ids])
        workload = folder / f'{start}.json'
        seeds = folder / f'{start}.seeds.json'
        workload.write_text(json.dumps(part), encoding='utf8')
        seeds.write_text(json.dumps([f"{spec['seed']}/{i}" for i in ids]), encoding='utf8')
        proc = stack.enter_context(subprocess.Popen(
            [self.exe, 'replay-policy', workload, seeds], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env))
        stack.callback(_stop, proc)
        flags = {k: spec.get(k, False) for k in ('live_ice', 'subroutines', 'captions', 'run_history', 'corp_text', 'access_links', 'current_links')}
        return Driver(proc, jobs, part['parallel'], part['forced_passes'], shadow=True, **flags,
                      chunks=self.audit if getattr(self.audit, 'chunk_size', None) else None,
                      on_complete=self.audit.submit if self.audit is not None else None,
                      defer_hashes=self.defer_hashes)

    @contextmanager
    def __call__(self, command, config, jobs, pool):
        self.trace = self.digests = None
        spec = self.spec
        if (pool is not None or config.get('version') != 2 or config.get('workers') != 2 or config.get('groups') != 2
                or any(config.get(k) for k in ('supervise', 'selective', 'search', 'refinement', 'pastStyle'))
                or len(jobs) != spec['games'] or config.get('seed') != spec['seed']
                or config.get('parallel') != spec['parallel'] or config.get('maxSteps') != POLICY_LIMIT
                or any(type(j.get('index')) is not int or j['index'] != i or j.get('practice')
                       or any(j.get(s) not in ('net', 'past') for s in SEATS) for i, j in enumerate(jobs))):
            raise ValueError('Incompatible two-cohort manual schedule or simulator settings')
        setting = os.environ.get('TRACE7_POLICY_THREADS', '1')
        if not setting.isascii() or not setting.isdecimal() or not 2 <= int(setting) <= 64 or int(setting) % 2:
            raise ValueError('Set TRACE7_POLICY_THREADS to an even total between 2 and 64')
        env = dict(os.environ, TRACE7_POLICY_THREADS=str(int(setting)//2))
        half = len(jobs)//2
        trace = [[] for _ in jobs]
        shards = []
        try:
            with ExitStack() as stack:
                folder = Path(stack.enter_context(TemporaryDirectory(dir=self.workload.parent)))
                for start in (0, half):
                    d = self._launch(stack, folder, jobs[start:start+half], start, env)
                    shards.append(d)
                    trace[start:start+half] = d.trace
                yield _Rollout(shards)
                if any(d.remaining[0] or d.pending for d in shards):
                    raise RuntimeError('Manual cohorts not fully drained')
                for d in shards:
                    d.process.stdin.close()
                for d in shards:
                    if d.process.wait(timeout=10) != 0 or d.process.stdout.read(1):
                        raise RuntimeError('Manual cohort failed to close cleanly')
        except Exception as error:
            # Index even incomplete prefixes by original deal for isolation.
            path = self.workload.with_suffix('.failed.json')
            try:
                with path.open('x', encoding='utf8') as f:
                    json.dump(trace, f)
                error.add_note(f'Unverified choice prefixes saved in {path}')
            except OSError as secondary:
                error.add_note(f'Could not save choice prefixes in {path}: {secondary}')
            raise
        self.trace = trace
        self.digests = [h.hexdigest() for d in shards for h in d.hashes]
