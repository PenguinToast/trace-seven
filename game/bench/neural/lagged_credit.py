"""Match the PPO population in both arms of a teacher-free rival experiment.

One Corp and one Runner per eight games act for a frozen clone. The
underlying arena and independent referee always see both complete seats.
Only use after ordinary unmodified credit and the final accepted audit.
"""
from hashlib import sha256
import json

import numpy as np

from paired_actor import SEATS, _verify


def rotation(games, seed, iteration):
    """Deal assignments depend only on the public experiment schedule."""
    if (type(games) is not int or games <= 0 or games % 8
            or type(seed) is not int or type(iteration) is not int or iteration < 0):
        raise ValueError('Expected a full rotation and integer schedule')
    order = sorted(range(games), key=lambda i: sha256(
        f'scratch-rotation-v1/{seed}/{iteration}/{i}'.encode()).digest())
    roles = [None] * games
    for ordinal, game in enumerate(order[:games // 4]):
        roles[game] = SEATS[ordinal % 2]
    return tuple(roles)


def local_roles(jobs, roles):
    ids = [j['index'] for j in jobs]
    if (not ids or any(type(i) is not int or not 0 <= i < len(roles) for i in ids)
            or len(set(ids)) != len(ids) or any(j != dict(index=i, corp='net', runner='net')
                                                 for j, i in zip(jobs, ids, strict=True))):
        raise ValueError('Invalid original indices or pilots')
    return tuple(roles[i] for i in ids)


def identify(jobs, results, trajectories, dispatched):
    """Tag before replace_games. Retry job numbers are subset-local."""
    if (len(results) != len(jobs) or len(jobs) != len(dispatched)
            or any(r['i'] != i or r['winner'] not in (*SEATS, None) for i, r in enumerate(results))):
        raise ValueError('Invalid rollout result order')
    expected = [(i, side) for i, r in enumerate(results) if r['winner'] for side in SEATS]
    for tape, (i, side) in zip(trajectories, expected, strict=True):
        if (not tape or tape.job != i or hasattr(tape, 'rotation')
                or tape[0][0][4] != SEATS.index(side)):
            raise ValueError('Mismatched local seat or repeated assignment')
        tape.rotation = (jobs[i]['index'], side, dispatched[i] == side)


def _update(digest, seq):
    logp, values, history = zip(*seq.behavior, strict=True)
    digest.update(len(seq.rows).to_bytes(4, 'little'))
    for data in (logp, values, history, seq.returns, seq.advantages):
        digest.update(np.asarray(data, dtype='<f4', order='C'))


def learner_credit(prepared, results, trajectories, traces, digests, roles):
    """Bind both seats to accepted actions and observations before exclusion."""
    sequences, masks, rollout, full_behavior, decisions, info = prepared
    games = len(results)
    n = games // 8
    if (not games or games % 8 or type(roles) is not tuple or len(roles) != games
            or roles.count(None) != 6*n or any(roles.count(s) != n for s in SEATS)
            or len(sequences) != len(trajectories) or len(sequences) != 2*games
            or masks or info):
        raise ValueError('Expected both seats with ordinary credit and a balanced rival assignment')
    selected, behavior = [], sha256()
    counts = {s: dict(seats=0, rows=0, decisions=0, excluded=0) for s in SEATS}
    for j, (result, trace, digest) in enumerate(zip(results, traces, digests, strict=True)):
        if result['i'] != j or result['winner'] not in SEATS:
            raise ValueError('Expected accepted final game order')
        pair = sequences[2*j:2*j+2]
        tapes = trajectories[2*j:2*j+2]
        _verify(pair, tapes, trace, digest)
        for side, seq, tape in zip(SEATS, pair, tapes, strict=True):
            excluded = roles[j] == side
            outcome = 1 if result['winner'] == side else -1
            if (getattr(tape, 'rotation', None) != (j, side, excluded)
                    or seq.result != outcome or seq.rows[-1][3] != outcome
                    or any(row[3] != 0 for row in seq.rows[:-1])):
                raise ValueError('Wrong frozen seat, original game or terminal label')
            choices = sum(int(row[1]) > 1 for row in seq.rows)
            stat = counts[side]
            if excluded:
                stat['excluded'] += choices
                continue
            stat['seats'] += 1
            stat['rows'] += len(seq.rows)
            stat['decisions'] += choices
            selected.append(seq)
            _update(behavior, seq)
    kept = sum(s['decisions'] for s in counts.values())
    if decisions != kept + sum(s['excluded'] for s in counts.values()):
        raise ValueError('Incomplete voluntary decision accounting')
    report = dict(all_behavior_sha256=full_behavior.hexdigest(), all_decisions=decisions,
                  roles_sha256=sha256(json.dumps(roles, separators=(',', ':')).encode()).hexdigest(),
                  seats=counts)
    return selected, [], rollout, behavior, kept, dict(rotation=report)
