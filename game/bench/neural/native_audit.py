"""Accept compact trajectories only after a complete independent TS replay."""
from collections import deque
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, suppress
import errno
import hashlib
import json
from pathlib import Path
from queue import Empty, SimpleQueue
import subprocess

from collect import sim_command

# Per training game, including forced passes. Keep aligned with both
# manual transports. Never credit an unfinished episode.
POLICY_LIMIT = 24_000


def replace_games(results, original, sim, recovered, fresh, retry):
    """Merge complete seat pairs in arena.play's sorted game and seat order."""
    games = len(results)
    missing = [i for i, result in enumerate(results) if result['winner'] is None]
    if (not missing or retry.retry != missing or len(recovered) != len(missing)
            or len(original) != 2*(games-len(missing)) or len(fresh) != 2*len(missing)
            or len(retry.trace) != len(missing) or len(retry.digests) != len(missing)):
        raise ValueError('Expected exactly two fresh seats for each retired deal')
    merged = []
    kept = 0
    replacements = {i: j for j, i in enumerate(missing)}
    for i in range(games):
        if i not in replacements:
            merged.extend(original[kept:kept+2])
            kept += 2
            continue
        j = replacements[i]
        if recovered[j]['i'] != j or recovered[j]['winner'] not in ('corp', 'runner'):
            raise ValueError('Incomplete or misrouted recovery')
        results[i] = dict(recovered[j], i=i)
        sim.trace[i], sim.digests[i] = retry.trace[j], retry.digests[j]
        merged.extend(fresh[2*j:2*j+2])
    return merged


def retire_disputes(results, original, disputed):
    """Remove both seats from each conflict, skipping already retired gaps."""
    active = [i for i, r in enumerate(results) if r['winner'] is not None]
    if len(original) != 2 * len(active) or not set(disputed).issubset(active):
        raise ValueError('Dispute outside completed native trajectories')
    kept = []
    for j, i in enumerate(active):
        if i in disputed:
            results[i] = dict(results[i], winner=None)
        else:
            kept.extend(original[2*j:2*j+2])
    return kept


def _schedule(file, runtime, workers):
    raw = file.read_bytes()
    n = json.loads(raw)['games']
    if type(n) is not int or n < 1 or type(workers) is not int or workers < 1:
        raise ValueError('Incomplete audit input')
    width = min(n, workers)
    if width > 64:
        raise ValueError('Too many replay processes')
    script = Path(__file__).resolve().parents[1] / 'rust' / 'audit.ts'
    return raw, n, width, [*sim_command(runtime)[:-1], script, file]


def _complete(n, results, choices, digests, *, retired=()):
    if not n == len(results) == len(choices) == len(digests):
        raise ValueError('Incomplete audit input')
    for i, r in enumerate(results):
        if i in retired:
            valid = r['winner'] is None
        else:
            valid = r['winner'] in ('corp', 'runner') and bool(choices[i])
        if r['i'] != i or not valid:
            raise ValueError('Incomplete audit input')


def _verify(i, row, result, digest):
    expected = dict(deal=i, winner=result['winner'], steps=result['steps'],
                    passes=result.get('forced_passes', 0), digest=digest)
    if not isinstance(row, dict):
        raise ValueError('Invalid replay evidence')
    if row != expected:
        fields = sorted(k for k in row.keys() | expected.keys() if row.get(k) != expected.get(k))
        raise ValueError(f'TS disagreement on deal {i} in {fields}')


def audit_games(file, runtime, workers, results, choices, digests, *, only=None):
    """Verify raw rows before labels, acting seats, chosen indices and outcomes.

    Workers receive the original registration pairs and global deal IDs, never
    the native winners or hashes. Any failure invalidates the entire update.
    """
    _, n, width, command = _schedule(file, runtime, workers)
    _complete(n, results, choices, digests)

    selected = range(n) if only is None else tuple(only)
    if not selected or len(set(selected)) != len(selected) or any(type(i) is not int or not 0 <= i < n for i in selected):
        raise ValueError('Invalid replay subset')
    width = min(width, len(selected))

    def check(start):
        deals = selected[start::width]
        requests = ''.join(json.dumps(dict(deal=i, choices=choices[i], complete=True))+'\n' for i in deals)
        out = subprocess.run(command, input=requests.encode(), stdout=subprocess.PIPE, check=True)
        rows = [json.loads(line) for line in out.stdout.splitlines()]
        if len(rows) != len(deals):
            raise ValueError('Missing or extra replay evidence')
        for i, row in zip(deals, rows, strict=True):
            _verify(i, row, results[i], digests[i])
        return rows

    with ThreadPoolExecutor(max_workers=width) as pool:
        return sorted((r for chunk in pool.map(check, range(width)) for r in chunk), key=lambda r: r['deal'])


def _can_replace(deal, row):
    """Allow a declared divergence or valid evidence that contradicts Rust."""
    if not isinstance(row, dict) or type(row.get('deal')) is not int or row['deal'] != deal:
        return False
    if set(row) == {'deal', 'mismatch'}:
        return type(row['mismatch']) is int and 0 <= row['mismatch'] <= POLICY_LIMIT
    return (set(row) == {'deal', 'winner', 'steps', 'passes', 'digest'}
            and row['winner'] in ('corp', 'runner') and type(row['steps']) is int
            and type(row['passes']) is int and 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
            and isinstance(row['digest'], str) and len(row['digest']) == 64
            and all(c in '0123456789abcdef' for c in row['digest']))


def _stop(processes):
    # Kill before joining. A worker can be blocked on either pipe.
    for proc in processes:
        if proc.poll() is None:
            with suppress(ProcessLookupError):
                proc.kill()


def _finish(processes):
    for proc in processes:
        proc.stdin.close()
    for proc in processes:
        if proc.wait(timeout=10):
            raise subprocess.CalledProcessError(proc.returncode, proc.args)
        if proc.stdout.read(1):
            raise ValueError('Extra replay evidence')


def _exchange(proc, item):
    proc.stdin.write(json.dumps(item).encode() + b'\n')
    proc.stdin.flush()
    line = proc.stdout.readline(4096)
    if not line.endswith(b'\n'):
        raise ValueError('Incomplete replay evidence')
    return json.loads(line)


class AuditWorkers:
    """One process group for a series of independently sealed updates."""

    def __init__(self):
        self._stack = ExitStack()
        self._processes = []
        self._generation = 0
        self._active = False
        self._busy = False

    def __enter__(self):
        if self._active or self._generation:
            raise RuntimeError('Expected fresh audit workers')
        self._active = True
        return self

    def __exit__(self, exc_type, exc, tb):
        self._active = False
        try:
            if exc_type is None:
                if self._busy:
                    raise RuntimeError('Unverified audit round')
                _finish(self._processes)
        finally:
            _stop(self._processes)
            self._stack.close()

    def acquire(self, command, width):
        if not self._active or self._busy:
            raise RuntimeError('No idle audit workers')
        if self._processes and (len(self._processes) != width or command != self._command):
            raise ValueError('Audit worker settings changed')
        self._busy = True
        self._generation += 1
        if not self._processes:
            self._command = command
            for _ in range(width):
                self._processes.append(self._stack.enter_context(subprocess.Popen(
                    command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)))
        return self._processes, self._generation

    def release(self):
        self._busy = False


class StreamAudit:
    """Replay completed deals during rollout. Only finish() can accept the batch."""

    def __init__(self, file, runtime, workers, *, report_mismatch=False, session=None):
        self.runtime = runtime
        self.report_mismatch = report_mismatch
        self.file = file
        self.raw, self.n, self.width, self.command = _schedule(file, runtime, workers)
        self._session = session
        if session is not None:
            self.command[-1] = '--persistent'
        if report_mismatch:
            self.command.append('--report-mismatch')
        self._resources = ExitStack()
        self._processes = []
        self._available, self._done = SimpleQueue(), SimpleQueue()
        self._sent = {}
        self._pool = None
        self._sealed = self._finished = False

    def __enter__(self):
        if self._pool is not None or self._sealed:
            raise RuntimeError('Expected a fresh streaming audit')
        try:
            if self._session is None:
                for _ in range(self.width):
                    self._processes.append(self._resources.enter_context(subprocess.Popen(
                        self.command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)))
            else:
                self._processes, self._generation = self._session.acquire(self.command, self.width)
            self._pool = ThreadPoolExecutor(max_workers=self.width)
            self._resources.callback(self._pool.shutdown, cancel_futures=True)
            if self._session is not None:
                self._counts = dict.fromkeys(self._processes, 0)
                opening = dict(open=self._generation, workload=str(self.file.resolve(strict=True)))
                expected = dict(opened=self._generation, schedule=hashlib.sha256(self.raw).hexdigest())
                self._barrier(opening, lambda _: expected)
            for proc in self._processes:
                self._available.put(proc)
            return self
        except BaseException:
            self._close()
            raise

    def _barrier(self, request, expected):
        futures = [(p, self._pool.submit(_exchange, p, request)) for p in self._processes]
        for proc, reply in futures:
            result, wanted = reply.result(timeout=120), expected(proc)
            # A JSON boolean compares equal to 0/1 in Python.
            if result != wanted or any(type(result[k]) is not type(v) for k, v in wanted.items()):
                raise ValueError('Wrong audit round, schedule or replay count')

    def _close(self):
        self._sealed = True
        if not self._finished:
            _stop(self._processes)
        try:
            self._resources.close()
        except OSError as error:
            # A buffered write to an exited child can fail again on close
            # (Windows also reports EINVAL). Preserve the original failure.
            if self._finished or error.errno not in (errno.EPIPE, errno.EINVAL):
                raise

    def __exit__(self, exc_type, exc, tb):
        self._close()
        if self._finished and self._session is not None:
            self._session.release()
        if exc_type is None and not self._finished:
            raise RuntimeError('Streaming audit ended without verification')

    def _replay(self, deal, choices):
        # Each child has one outstanding request. The first idle child takes
        # the next complete deal regardless of its original simulator slot.
        proc = self._available.get_nowait()
        try:
            row = _exchange(proc, dict(deal=deal, choices=choices, complete=True))
            if self._session is not None:
                self._counts[proc] += 1
            return deal, row
        finally:
            self._available.put(proc)

    def _check_deal(self, deal):
        if self._pool is None or self._sealed:
            raise RuntimeError('Expected an active streaming audit')
        if type(deal) is not int or not 0 <= deal < self.n or deal in self._sent:
            raise ValueError('Duplicate or unknown replay deal')

    def submit(self, deal, choices):
        self._check_deal(deal)
        frozen = tuple(choices)
        if not frozen or any(type(i) is not int or i < 0 for i in frozen):
            raise ValueError('Invalid replay choices')
        future = self._dispatch(deal, frozen)
        self._sent[deal] = frozen
        future.add_done_callback(self._done.put)

    def _dispatch(self, deal, frozen):
        return self._pool.submit(self._replay, deal, frozen)

    def _drain_prefixes(self, retired):
        """Whole-game workers never saw any part of a retired deal."""

    def finish(self, results, choices, digests, *, repair=None, retired=()):
        """Optionally replace entire disputed games, then require fresh strict evidence."""
        if self.report_mismatch != (repair is not None):
            raise ValueError('Mismatch recovery requires an explicit replay handler')
        if self._pool is None or self._sealed:
            raise RuntimeError('Expected an active streaming audit')
        self._sealed = True
        # Only marked incomplete games may lack a replay. They must receive
        # a new, strictly verified pair alongside any completed disagreements.
        pending = set(retired)
        if pending and (repair is None or len(pending) != len(retired)
                        or any(type(i) is not int or not 0 <= i < self.n for i in pending)):
            raise ValueError('Invalid retired deals')
        _complete(self.n, results, choices, digests, retired=pending)
        if self._sent.keys() != set(range(self.n)) - pending:
            raise ValueError('Missing submitted replay')
        self._drain_prefixes(pending)
        disputed = {}
        rows = [None] * self.n
        for _ in self._sent:
            try:
                future = self._done.get(timeout=120)  # progress deadline, independent of batch size
            except Empty as error:
                raise TimeoutError('Stalled streaming replay') from error
            deal, row = future.result()
            try:
                _verify(deal, row, results[deal], digests[deal])
            except ValueError:
                if not self.report_mismatch or not _can_replace(deal, row):
                    raise
                disputed[deal] = row
            rows[deal] = row
        if self._session is None:
            _finish(self._processes)
        else:
            self._barrier(dict(seal=self._generation),
                          lambda p: dict(sealed=self._generation, checked=self._counts[p]))
        if any(tuple(choices[i]) != original for i, original in self._sent.items()):
            raise ValueError('Replay choices changed after submission')
        if self.file.read_bytes() != self.raw:
            raise ValueError('Manual schedule changed during replay')
        replacements = pending.union(disputed)
        if replacements:
            repair(dict(sorted(disputed.items())))
            # Keep the global deal and both deck lists. A second disagreement,
            # including on a replacement, is always fatal.
            for row in audit_games(self.file, self.runtime, self.width, results, choices, digests,
                                   only=sorted(replacements)):
                rows[row['deal']] = row
            if self.file.read_bytes() != self.raw:
                raise ValueError('Manual schedule changed during recovery')
            for i, row in enumerate(rows):
                if i not in replacements and tuple(choices[i]) != self._sent[i]:
                    raise ValueError('Unrelated choices changed during recovery')
                _verify(i, row, results[i], digests[i])
        self._finished = True
        return rows


def staggered_offsets(deal):
    """Spread 384 simultaneous starts over 81 ticks, then offer one more prefix."""
    first = 128 + (deal * 73) % 81
    return first, first + 192


class ChunkAudit(StreamAudit):
    """Replay consecutive prefixes on a fixed child. Only whole receipts count."""

    def __init__(self, file, runtime, workers, *, chunk_size, session, report_mismatch=False, staggered=False):
        if session is None or type(chunk_size) is not int or not 1 <= chunk_size <= POLICY_LIMIT:
            raise ValueError('Expected persistent workers and a positive replay chunk size')
        if staggered and chunk_size != 128:
            raise ValueError('Staggered replay requires a base chunk of 128 choices')
        super().__init__(file, runtime, workers, report_mismatch=report_mismatch, session=session)
        self.command[self.command.index('--persistent')] = '--chunks'
        self.chunk_size = chunk_size
        self._prefixes = {}
        self._lanes = {}
        self.staggered = staggered
        self.staggered_offered = self.staggered_sent = 0
        self._assigned = {}
        self._offered = {}

    def _part(self, proc, request):
        reply = _exchange(proc, request)
        deal = request['deal']
        if request.get('complete'):
            self._counts[proc] += 1
            return deal, reply
        if request.get('retire'):
            expected = dict(retired=deal, offset=request['offset'])
        else:
            expected = dict(deal=deal, offset=request['offset'] + len(request['choices']))
        if reply != expected or any(type(v) is not int for v in reply.values()):
            raise ValueError('Wrong replay prefix acknowledgement')

    def _depth(self, proc):
        if proc not in self._lanes:
            return 0
        pending = self._lanes[proc][1]
        while pending and pending[0].done():
            pending.popleft().result()
        return len(pending)

    def _route(self, deal, optional):
        if not self.staggered:
            return self._processes[deal % self.width]
        # A live cursor belongs to one referee. Until the first actual send,
        # prefer an idle child, then the shortest queue. Keep at most one
        # optional packet waiting behind the active request on any pipe.
        proc = self._assigned.get(deal)
        if proc is None:
            proc = min(self._processes, key=self._depth)
        if optional and self._depth(proc) >= 2:
            return None
        self._assigned[deal] = proc
        return proc

    def _enqueue(self, deal, offset, **part):
        # The actor owns these queues. A child owns all live cursors for its
        # deals, with at most one request on each pipe at any instant.
        proc = self._route(deal, not part.get('complete') and not part.get('retire'))
        if proc is None:
            return None
        if proc not in self._lanes:
            pool = ThreadPoolExecutor(max_workers=1)
            self._resources.callback(pool.shutdown, cancel_futures=True)
            self._lanes[proc] = pool, deque()
        pool, pending = self._lanes[proc]
        # Bound the unsent work, including short games and terminal frames.
        while pending and (len(pending) >= 64 or pending[0].done()):
            pending[0].result(timeout=120)
            pending.popleft()
        request = dict(generation=self._generation, deal=deal, offset=offset, **part)
        future = pool.submit(self._part, proc, request)
        pending.append(future)
        return future

    def progress(self, deal, trace):
        self._check_deal(deal)
        offset = len(self._prefixes.get(deal, ()))
        if self.staggered:
            index = self._offered.get(deal, 0)
            if index >= 2 or len(trace) != staggered_offsets(deal)[index]:
                raise ValueError('Out-of-order staggered replay prefix')
            self._offered[deal] = index + 1
            self.staggered_offered += 1
        elif len(trace) != offset + self.chunk_size or len(trace) > POLICY_LIMIT:
            raise ValueError('Out-of-order replay prefix')
        chunk = tuple(trace[offset:])
        if any(type(i) is not int or i < 0 for i in chunk):
            raise ValueError('Invalid replay prefix')
        if self._enqueue(deal, offset, choices=chunk, complete=False) is not None:
            self._prefixes.setdefault(deal, []).extend(chunk)
            if self.staggered:
                self.staggered_sent += 1

    def _dispatch(self, deal, frozen):
        prefix = self._prefixes.get(deal, ())
        offset = len(prefix)
        if frozen[:offset] != tuple(prefix):
            raise ValueError('Replay prefix changed before completion')
        future = self._enqueue(deal, offset, choices=frozen[offset:], complete=True)
        self._prefixes.pop(deal, None)
        return future

    def _drain_prefixes(self, retired):
        for deal, prefix in self._prefixes.items():
            if deal not in retired:
                raise ValueError('Unfinished replay prefix')
            self._enqueue(deal, len(prefix), retire=True)
        for _, pending in self._lanes.values():
            for future in pending:
                future.result(timeout=120)
