"""Persistent replay for independent two-round training checks.

Begin only after acceptance of the full original game. No worker sees a
model, a target or a future action before the actor has selected it.
"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
from time import perf_counter

from checkpoint_window import require
from native import POLICY_LIMIT
from native_audit import AuditWorkers

SERVER = Path(__file__).resolve().parent/'offline/fork_session.ts'


def exchange(child, message):
    child.stdin.write(json.dumps(message, separators=(',', ':')).encode()+b'\n')
    child.stdin.flush()
    line = child.stdout.readline(1 << 24)
    require(line.endswith(b'\n'), 'Incomplete session reply')
    reply = json.loads(line)
    require(isinstance(reply, dict) and set(reply) == {'generation', 'op', 'result'}
            and type(reply['generation']) is int and reply['generation'] == message['generation']
            and reply['op'] == message['op'], 'Stale fork replay')
    return reply['result']


def receipts(cuts, checks, report):
    require(type(checks) is list and len(checks) == len(cuts), 'Missing fork receipts')
    disputed = {}
    for c, check in zip(cuts, checks, strict=True):
        if report and c['end'] == 'retired':
            require(check is None, 'Retired cut has a receipt')
            continue
        require(type(check) is dict and type(check.get('deal')) is int
                and check['deal'] == c['deal'], 'Wrong deal in fork replay')
        if report and check.get('mismatch') is True:
            step = check.get('step')
            require(set(check) == {'deal', 'mismatch', 'step'} and type(step) is int
                    and c['root'] < step <= POLICY_LIMIT, 'Invalid fork dispute')
            disputed[c['deal']] = step
        else:
            require(all(type(check.get(k)) is int for k in ('root', 'steps', 'passes', 'tick'))
                    and check == dict(deal=c['deal'], root=c['root'], end=c['end'], steps=c['steps'],
                                      passes=c['passes'], tick=len(c['choices']), digest=c['digest']),
                    'Independent fork referee disagreed')
    return disputed


class Session:
    """One in-flight group. Any protocol failure invalidates the entire session."""

    def __init__(self, workers):
        require(type(workers) is int and 1 <= workers <= 64, 'Invalid replay width')
        self.width = workers
        self.workers = AuditWorkers()
        self.pool = ThreadPoolExecutor(max_workers=workers)
        self.pending = None
        self.sealed = 0

    def __enter__(self):
        self.workers.__enter__()
        return self

    def __exit__(self, *exc):
        try:
            self.workers.__exit__(*exc)  # kill on error before joining pipe readers
        finally:
            self.pool.shutdown(wait=True, cancel_futures=True)

    def _send(self, op, batch, **fields):
        self.deadline = perf_counter()+240
        self.futures = [self.pool.submit(exchange, child, dict(
            generation=self.generation, op=op, batch=batch[i::self.width], **fields))
            for i, child in enumerate(self.processes)]

    def _read(self):
        return [f.result(timeout=max(0., self.deadline-perf_counter())) for f in self.futures]

    def _start(self, op, work, batch, report):
        # Bound retained JIT and heap growth. Rotate only sealed groups,
        # never between the prefix and suffix or after a protocol error.
        if self.sealed == 8:
            self.workers.__exit__(None, None, None)
            self.workers = AuditWorkers().__enter__()
            self.sealed = 0
        self.processes, self.generation = self.workers.acquire(['bun', SERVER], self.width)
        ids = [c['deal'] for c in batch]
        require(type(report) is bool and ids and all(type(i) is int and i >= 0 for i in ids)
                and ids == sorted(set(ids)), 'Invalid fork schedule')
        self.report = report
        path = Path(work).resolve(strict=True)
        self._send(op, batch, path=str(path), schedule=sha256(path.read_bytes()).hexdigest(), report=report)

    def _collect(self, cuts):
        disputes = {}
        for i, checks in enumerate(self._read()):
            disputes.update(receipts(cuts[i::self.width], checks, self.report))
        self.workers.release()
        self.sealed += 1
        self.pending = None
        return disputes

    def whole(self, work, cuts, *, report=False):
        """Persistent serial control using the pinned full referee, excluding retirements."""
        self._start('whole', work, cuts, report)
        return self._collect(cuts)

    def begin(self, work, packets, *, report=False):
        self._start('begin', work, packets, report)
        self.pending = tuple(p['deal'] for p in packets)

    def ready(self):
        """Optional timing barrier. No observations or partial results escape."""
        require(self.pending is not None, 'Missing fork opening')
        for i, n in enumerate(self._read()):
            require(type(n) is int and n == len(self.pending[i::self.width]), 'Wrong fork opening count')

    def finish(self, cuts):
        """Check every prefix, including discarded cases, before returning any disputes."""
        require(self.pending is not None and all(type(c['deal']) is int for c in cuts)
                and tuple(c['deal'] for c in cuts) == self.pending, 'Wrong fork order or coverage')
        self.ready()
        self._send('finish', cuts)
        return self._collect(cuts)


def play(session, net, actor, work, live, group, *, bf16=False, graphs=None):
    """One attempt for fork_resume's recovery loop. Reject disputed values upstream."""
    import fork_batch
    import fork_wire

    start = perf_counter()
    report = actor is not None

    def drive(plans, answer):
        session.begin(work, [p.packet() for p in plans], report=report)
        return fork_wire.provisional(actor, work, plans, answer, recover=report)

    values, cuts, rows = fork_batch.attempt(net, live, group, drive, bf16=bf16,
                                            graphs=graphs, restartable=True)
    simulated = perf_counter()
    disputes = session.finish(cuts) if cuts else {}
    timing = dict(rows=rows, actor_s=simulated-start, verify_s=perf_counter()-simulated)
    return values, cuts, disputes, timing


def supplement(session, net, exe, work, live, *, bf16=False, graphs=None):
    """Repeat E1364's recovery rule with overlapped independent replay.

    Live repairs bypass the native path. Discard a disputed value before
    re-running its opening. Never let a reference attempt request a retry.
    """
    require(exe is not None, 'Missing native actor')
    ids = [i for i, root in enumerate(live['data']) if 'tick' in root]
    repaired = live['replayed']
    require(all(type(i) is int and 0 <= i < len(live['data']) for i in repaired)
            and repaired == sorted(set(repaired)), 'Invalid ordinary repairs')
    known = set(ids).intersection(repaired)
    details, values, accepted = {}, {}, {}

    def run(group, actor, phase):
        forecast, cuts, disputes, stats = play(session, net, actor, work, live, group,
                                               bf16=bf16, graphs=graphs)
        retired = {c['deal']: c['steps'] for c in cuts if c['end'] == 'retired'}
        require([c['deal'] for c in cuts] == group and set(forecast) == set(group)-retired.keys()
                and disputes.keys() <= forecast.keys() and (actor is not None or not (retired or disputes)),
                'Invalid alternative recovery')
        details[phase] = stats
        for cut in cuts:
            i = cut['deal']
            if i not in retired and i not in disputes:
                require(i not in accepted, 'Duplicate alternative')
                values[i], accepted[i] = forecast[i], cut
        return retired, disputes

    retired, disputes = run([i for i in ids if i not in known], exe, 'native')
    retry = sorted(known | retired.keys() | disputes.keys())
    if retry:
        run(retry, None, 'reference')
    require(set(values) == set(accepted) == set(ids), 'Incomplete alternative coverage')
    cost = dict(ordinary=sorted(known), retired=retired, disputed=disputes, replayed=retry, **details)
    return {i: values[i] for i in ids}, [accepted[i] for i in ids], cost
