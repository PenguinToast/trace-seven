"""E1341. Sparse batched two-round counterfactuals with independent receipts.

Only for already verified training games. Carry a copy of the original
SHA state through the observed root, then verify the short trajectory
against BOTH the actual network rows and the TypeScript replay. This
protocol has no training-game result for a bootstrap observation.
"""
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
import json
import os
from pathlib import Path
from struct import Struct
import subprocess
from tempfile import TemporaryDirectory

import numpy as np

from checkpoint_window import require
from native import HEADER, ROW, COMPACT, SEATS, POLICY_LIMIT, read
from plan_features import main_menu

MAGIC = 0x37544601
STOP = Struct('<IIII32s')
ENDS = (*SEATS, 'bootstrap')
REFEREE = Path(__file__).resolve().parent/'offline/fork_verify.ts'


@dataclass(frozen=True)
class Prefix:
    deal: int
    choices: tuple[int, ...]  # includes the extra action
    turn: int
    observed: object  # live hashlib state through the unchosen observation

    def packet(self):
        require(type(self.deal) is int and 0 <= self.deal < 2**32
                and 0 < len(self.choices) <= POLICY_LIMIT
                and all(type(x) is int and 0 <= x < 32768 for x in self.choices)
                and type(self.turn) is int and self.turn >= 0, 'Invalid branch prefix')
        return dict(deal=self.deal, choices=list(self.choices), opening=self.observed.hexdigest())


def decode(stream, active, *, recover=False):
    endings = (*ENDS, 'retired') if recover else ENDS
    magic, size, n, done = HEADER.unpack(read(stream, HEADER.size))
    require(magic == MAGIC and 0 < n+done and max(n, done) <= len(active)
            and done*STOP.size+n*ROW.size <= size <= (1 << 29), 'Bad fork frame')
    buf = read(stream, size)
    stops, rows, pos = {}, [], 0
    for _ in range(done):
        i, outcome, steps, passes, digest = STOP.unpack_from(buf, pos)
        pos += STOP.size
        require(i in active and i not in stops and outcome < len(endings)
                and 0 <= passes < steps <= POLICY_LIMIT and (outcome < 2 or steps < POLICY_LIMIT),
                'Invalid fork finish')
        stops[i] = dict(end=endings[outcome], steps=steps, passes=passes, digest=digest.hex())
    expected = active - {i for i, r in stops.items() if r['end'] != 'bootstrap'}
    for _ in range(n):
        require(pos+ROW.size <= size, 'Short row header')
        i, count = ROW.unpack_from(buf, pos)
        pos += ROW.size
        require(i in expected and count >= 52 and pos+2*count <= size, 'Bad fork row')
        expected.remove(i)
        data = buf[pos:pos+2*count]
        pos += 2*count
        board, moves, answer, outcome, seat = COMPACT.unpack_from(data)
        require(board > 0 and moves > 0 and count == 52+board*33+moves*36 and seat in (0, 1)
                and answer == -1 and outcome == 0 and data.endswith(b'\xff\xff'*board),
                'Invalid or privileged fork observation')
        rows.append(dict(i=i, side=SEATS[seat], row=data))
    require(pos == size and not expected, 'Incomplete branch frame')
    return rows, stops


def _verify_slice(work, cuts, compact, report):
    command = ['bun', REFEREE, work]
    if compact:
        command.append('--compact')
    if report:
        command.append('--report-mismatch')
    result = subprocess.run(command, check=True, timeout=240, stdout=subprocess.PIPE,
                            input=json.dumps(cuts, separators=(',', ':')).encode())
    witnesses = json.loads(result.stdout)
    disputed = {}
    require(type(witnesses) is list and len(witnesses) == len(cuts), 'Missing fork receipts')
    for c, check in zip(cuts, witnesses, strict=True):
        if report and isinstance(check, dict) and check.get('mismatch') is True:
            step = check.get('step')
            require(set(check) == {'deal', 'mismatch', 'step'} and type(check['deal']) is int
                    and check['deal'] == c['deal'] and type(step) is int
                    and c['root'] < step <= POLICY_LIMIT, 'Invalid fork dispute')
            disputed[c['deal']] = step
        else:
            require(check == dict(deal=c['deal'], root=c['root'], end=c['end'], steps=c['steps'],
                                  passes=c['passes'], tick=len(c['choices']), digest=c['digest']),
                    'Independent fork referee disagreed')
    return disputed


def referee(work, cuts, *, workers=1, compact=False, report=False):
    """Shard only replay work. Keep the complete input, ordinal and digest for each deal."""
    require(type(workers) is int and 1 <= workers <= 64 and type(compact) is bool
            and type(report) is bool and cuts
            and all(type(c['deal']) is int and c['deal'] >= 0 for c in cuts)
            and all(a['deal'] < b['deal'] for a, b in zip(cuts, cuts[1:])), 'Invalid fork audit schedule')
    width = min(workers, len(cuts))
    if width == 1:
        return _verify_slice(work, cuts, compact, report)
    with ThreadPoolExecutor(max_workers=width) as pool:
        jobs = [pool.submit(_verify_slice, work, cuts[i::width], compact, report) for i in range(width)]
        return {i: step for job in jobs for i, step in job.result().items()}


def stream(child, plans, packets, answer, *, recover=False):
    hashes, turns, traces, finishes = {}, {}, {}, {}
    for p in plans:
        h = hashes[p.deal] = p.observed.copy()
        h.update(p.choices[-1].to_bytes(4, 'little'))
        turns[p.deal] = p.turn
        traces[p.deal] = list(p.choices)
    active = set(traces)
    while active:
        rows, stops = decode(child.stdout, active, recover=recover)
        pending = {}
        for item in rows:
            i, raw = item['i'], item['row']
            hashes[i].update(len(raw).to_bytes(4, 'little'))
            hashes[i].update(raw)
            r = np.frombuffer(raw, dtype='<i2', count=52)
            at_stop = r[1] > 1 and main_menu(r[4:]) and r[6] >= turns[i]+2
            require(bool(at_stop) == (i in stops), 'Wrong first two-round cutoff')
            if not at_stop:
                pending[i] = int(r[1])
        for i, stop in stops.items():
            require(hashes[i].hexdigest() == stop['digest']
                    and len(traces[i]) == stop['steps']-stop['passes'], 'Branch transcript mismatch')
        # The policy may use these rows for either a decision or a bootstrap.
        # Do not send it a sibling's observed trajectory or terminal outcome.
        moves = answer(rows, frozenset(pending)) if rows else {}
        require(moves.keys() == pending.keys() and all(type(moves[i]) is int and 0 <= moves[i] < width
                                                       for i, width in pending.items()), 'Invalid suffix answer')
        if pending:
            replies = bytearray()
            for i in pending:
                require(len(traces[i]) < POLICY_LIMIT, 'Branch reached decision limit')
                traces[i].append(moves[i])
                word = moves[i].to_bytes(4, 'little')
                replies.extend(word)
                hashes[i].update(word)
            child.stdin.write(replies)
            child.stdin.flush()
        active.difference_update(stops)
        finishes.update(stops)
    child.stdin.close()
    require(not child.stdout.read(1) and child.wait(timeout=15) == 0, 'Trailing or failed fork stream')
    return [dict(deal=p['deal'], opening=p['opening'], root=len(p['choices'])-1, move=p['choices'][-1],
                 choices=traces[p['deal']], **finishes[p['deal']]) for p in packets]


def provisional(exe, work, plans, answer, *, recover=False):
    """Actor transport only. All returned transcripts still require independent replay."""
    require(not recover or exe is not None, 'Reference replay cannot retire')
    command = [exe, 'fork-policy'] if exe is not None else ['bun', REFEREE.with_name('fork_reference.ts')]
    env = dict(os.environ, TRACE7_FORK_RETIRE='1' if recover else '0')
    packets = [p.packet() for p in plans]
    require(packets and [p.deal for p in plans] == sorted({p.deal for p in plans}), 'Wrong fork order')
    with TemporaryDirectory() as temporary:
        path = Path(temporary)/'prefixes.json'
        path.write_bytes(json.dumps(packets, separators=(',', ':')).encode())
        with subprocess.Popen([*command, work, path], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, env=env) as child:
            try:
                return stream(child, plans, packets, answer, recover=recover)
            finally:
                if child.poll() is None:
                    child.kill()


def drive(exe, work, plans, answer, *, workers=1, compact=False):
    """Return only trajectories accepted by the actor and independent replay."""
    cuts = provisional(exe, work, plans, answer)
    referee(work, cuts, workers=workers, compact=compact)
    return cuts
