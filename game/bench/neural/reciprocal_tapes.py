"""Exchange verified compact-9 seats between two local Scratch learners.

One file per direction and update. The caller supplies the authenticated
receipt, knows the source of each deal, and unlinks the file after readback.
No process pointers, pickle, memory mappings or references to the writer.
"""
from hashlib import sha256
import os
from pathlib import Path
import re
from struct import Struct

import numpy as np

from learning import Sequence, credit
from native_audit import POLICY_LIMIT


_FILE = Struct('<8sI')    # format, number of deals
_MAGIC = b'T7SEAT01'
_SEAT = Struct('<IBbIQ')  # deal ordinal, seat, outcome, rows, int16 words
_SIDES = ('corp', 'runner')
_HIDDEN = 192
_F32 = np.dtype('<f4')
_I16 = np.dtype('<i2')
_MAX_BYTES = 8 << 30


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def _width(data, start):
    _require(start + 5 <= len(data), 'Incomplete compact header')
    board, actions = int(data[start]), int(data[start+1])
    _require(board > 0 and actions > 0, 'Missing board or legal menu')
    return 52 + 33*board + 36*actions


def _validate(seq):
    """Check whole-seat chronology and exact ordinary, pre-shuffle credit."""
    _require(isinstance(seq, Sequence) and type(seq.result) is int and seq.result in (-1, 1)
             and seq.hazard is None and seq.milestones is None and seq.value_weights is None
             and isinstance(seq.rows, list) and isinstance(seq.behavior, list), 'Expected ordinary PPO seat')
    n = len(seq.rows)
    _require(0 < n <= POLICY_LIMIT and n == len(seq.behavior)
             and all(isinstance(x, np.ndarray) and x.dtype == _F32 and x.shape == (n,)
                     for x in (seq.returns, seq.advantages)), 'Incomplete seat history or credit')
    decisions = 0
    for i, row in enumerate(seq.rows):
        _require(isinstance(row, np.ndarray) and row.dtype == _I16 and row.ndim == 1
                 and len(row) == _width(row, 0) and 0 <= row[2] < row[1]
                 and row[3] == (seq.result if i+1 == n else 0)
                 and row[4] == seq.rows[0][4] and row[4] in (0, 1)
                 and row[-int(row[0]):].tobytes() == b'\xff\xff' * int(row[0]),
                 'Invalid compact row, outcome, seat or privileged label')
        decisions += int(row[1] > 1)
    check = Sequence(seq.rows, seq.result, seq.behavior)
    credit(check, .8, .95)
    _require(seq.returns.tobytes() == check.returns.tobytes()
             and seq.advantages.tobytes() == check.advantages.tobytes(), 'Modified actor or critic credit')
    return int(seq.rows[0][4]), decisions


def _check_behavior(steps):
    _require(np.isfinite(steps).all() and (steps[:, 0] <= 0).all() and (np.abs(steps[:, 1]) <= 1).all(),
             'Invalid action probability, value or history')


def _pack(seq):
    n = len(seq.rows)
    steps = np.empty((n, 2+_HIDDEN), dtype=_F32)
    for i, (logp, value, hidden) in enumerate(seq.behavior):
        _require(type(logp) is float and type(value) is float
                 and isinstance(hidden, np.ndarray) and hidden.dtype == _F32
                 and hidden.shape == (_HIDDEN,), 'Expected native behavior and 192-unit history')
        steps[i, :2] = logp, value
        steps[i, 2:] = hidden
        _require(float(steps[i, 0]) == logp and float(steps[i, 1]) == value,
                 'Behavior is not exactly representable in FP32')
    _check_behavior(steps)
    return steps


def write(path: Path, selected: list[Sequence]) -> dict:
    """Create exclusively. Publish the returned receipt only after close."""
    _require(isinstance(selected, list) and selected and len({id(s) for s in selected}) == len(selected),
             'Expected one distinct seat per deal')
    digest = sha256()
    rows = decisions = 0
    out = path.open('xb')
    try:
        with out:
            def emit(data):
                buf = memoryview(data).cast('B')
                _require(out.tell() + len(buf) <= _MAX_BYTES, 'Tape exceeds transfer limit')
                if out.write(buf) != len(buf):
                    raise OSError('Incomplete tape write')
                digest.update(buf)

            emit(_FILE.pack(_MAGIC, len(selected)))
            for deal, seq in enumerate(selected):
                seat, count = _validate(seq)
                steps = _pack(seq)
                words = np.concatenate(seq.rows, dtype=_I16)
                emit(_SEAT.pack(deal, seat, seq.result, len(seq.rows), len(words)))
                emit(words)
                emit(steps)
                emit(np.stack((seq.returns, seq.advantages), dtype=_F32))
                rows += len(seq.rows)
                decisions += count
            size = out.tell()
    except BaseException:
        path.unlink(missing_ok=True)
        raise
    return dict(sha256=digest.hexdigest(), bytes=size, seats=len(selected), rows=rows, decisions=decisions)


def read(path: Path, receipt: dict, sides: tuple[str, ...]) -> list[Sequence]:
    """Return only a complete, verified set of seats in original deal order."""
    _require(type(receipt) is dict and set(receipt) == {'sha256', 'bytes', 'seats', 'rows', 'decisions'}
             and isinstance(receipt['sha256'], str) and re.fullmatch('[0-9a-f]{64}', receipt['sha256'])
             and all(type(receipt[k]) is int for k in ('bytes', 'seats', 'rows', 'decisions'))
             and isinstance(sides, tuple) and all(s in _SIDES for s in sides)
             and 0 < len(sides) == receipt['seats'] <= receipt['rows'] <= len(sides)*POLICY_LIMIT
             and 0 <= receipt['decisions'] <= receipt['rows']
             and 0 < receipt['bytes'] <= _MAX_BYTES, 'Invalid tape receipt or seats')
    digest = sha256()
    selected = []
    rows = decisions = 0
    with path.open('rb') as source:
        _require(os.fstat(source.fileno()).st_size == receipt['bytes'], 'Wrong tape size')

        def take(n):
            _require(n <= receipt['bytes'] - source.tell(), 'Truncated tape')
            data = source.read(n)
            _require(len(data) == n, 'Incomplete tape read')
            digest.update(data)
            return data

        _require(_FILE.unpack(take(_FILE.size)) == (_MAGIC, len(sides)), 'Wrong tape format or seat count')
        for deal, side in enumerate(sides):
            index, seat, result, n, size = _SEAT.unpack(take(_SEAT.size))
            _require(index == deal and seat == _SIDES.index(side) and result in (-1, 1)
                     and 0 < n <= POLICY_LIMIT and rows+n <= receipt['rows']
                     and n*(52+33+36) <= size <= n*(52+69*32767), 'Wrong deal, seat or history size')
            words = np.frombuffer(take(2*size), dtype=_I16)
            obs = []
            start = 0
            for _ in range(n):
                end = start + _width(words, start)
                _require(end <= size, 'Incomplete compact row')
                obs.append(words[start:end])
                start = end
            _require(start == size, 'Unexpected trailing observations')
            steps = np.frombuffer(take(4*n*(2+_HIDDEN)), dtype=_F32).reshape(n, 2+_HIDDEN)
            _check_behavior(steps)
            behavior = [(float(step[0]), float(step[1]), step[2:]) for step in steps]
            targets = np.frombuffer(take(8*n), dtype=_F32).reshape(2, n)
            seq = Sequence(obs, result, behavior, targets[0], targets[1])
            actual, count = _validate(seq)
            _require(actual == seat, 'Wrong observation seat')
            rows += n
            decisions += count
            selected.append(seq)
        _require(not source.read(1) and source.tell() == receipt['bytes'] and rows == receipt['rows']
                 and decisions == receipt['decisions'] and digest.hexdigest() == receipt['sha256'],
                 'Wrong tape digest or counts')
    return selected
