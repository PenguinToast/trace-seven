"""E1029. Frame score columns and one seat scan for ordinary CPU credit.

Only for the isolated E991 replay bench. The recorded tuple layout and
the two SHA-256 streams are unchanged. No rollout hashing thread, extra
model inputs, learned targets, converted clocks or replay priorities.
"""
from hashlib import sha256
import json

import numpy as np

from arena import Trajectory
from learning import Sequence
from stream_fixture import require


def record(pending, seats, rows, moves, output, width, record_menu):
    """Select the sampled score and convert old scalars once per frame."""
    n = len(seats)
    require(not record_menu and 0 < n <= 384 and output.dtype == np.float32
            and width > 0 and output.shape == (n, width+193), 'Expected a packed E991 frame')
    # The caller owns a private copy of this score frame. Preserve the
    # exact 192 floats and the frame's ownership for each hidden view.
    logp = output[np.arange(n), moves].tolist()
    values = output[:, width].tolist()
    hidden = output[:, width+1:]
    for seat, row, move, p, v, h in zip(seats, rows, moves, logp, values, hidden, strict=True):
        if not 0 <= move < row.item(1) <= width:
            raise ValueError('Choice outside legal menu')
        row[2] = move
        if seat not in pending:
            pending[seat] = Trajectory(seat[0])
        pending[seat].append((row, p, v, h))


def prepare(results, trajectories, games, uncertainty, pump_spec):
    """One transpose per seat. Hash the exact rows, then reuse the action clock."""
    require(not uncertainty and pump_spec is None and len(results) == games > 0
            and len(trajectories) == 2*games, 'Expected ordinary complete trajectories')
    rollout = sha256(json.dumps(results, sort_keys=True).encode())
    behavior = sha256()
    observe, consume = rollout.update, behavior.update
    sequences, choices = [], 0
    for t in trajectories:
        rows, ps, values, memory = zip(*t, strict=True)
        n = len(rows)
        result = rows[-1].item(3)
        require(result in (-1, 1), 'Incomplete seat')
        active = []
        for row in rows:
            observe(row)
            active.append(row.item(1) > 1)
        choices += active.count(True)
        # Python floats throughout the recurrences, one rounding per
        # published f32 target. Forced transitions never advance GAE.
        returns, advantages = [0.]*n, [0.]*n
        actor = critic = result
        for j in range(n-1, -1, -1):
            old = values[j]
            if type(old) is not float:
                raise ValueError('Expected recorded Python floats')
            returns[j] = critic
            delta = actor-old
            advantages[j] = delta
            if active[j]:
                actor = old + .8*delta
                critic = old + .95*(critic-old)
        ret = np.asarray(returns, dtype='<f4')
        adv = np.asarray(advantages, dtype='<f4')
        consume(n.to_bytes(4, 'little'))
        for field in (ps, values, memory):
            consume(np.asarray(field, dtype='<f4', order='C'))
        consume(ret)
        consume(adv)
        sequences.append(Sequence(list(rows), result, list(zip(ps, values, memory, strict=True)), ret, adv))
    return sequences, [], rollout, behavior, choices, {}
