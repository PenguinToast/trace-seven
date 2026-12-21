"""E1002. Sparse collection of E994 contexts on the sealed E900/E991 learner.

In an offline copy, call enable_order on the pinned native.py BEFORE other
edits. Leave record_menu off. With ordinary two-seat compact-9-pass training,
call accept after StreamAudit.finish and final credit (after any replacements),
before dropping trajectories. Pass only the final report. Train both passes
against memory.draw(update, ...), then checkpoint the returned successor's
snapshot and digest WITH the updated learner, cursor, optimizer and RNG. On
an interrupted update restore the previous complete checkpoint and replay.

arena._record keeps the pre-action hidden state as a view into its frame
of [log_softmax, value, hidden]. Both the synchronous and pinned paths own
stable CPU storage. Resolve only the selected views while still alive. No
extra sampler draw, tensor transfer, per-step menu copy or second forward.
Like PPO this trusts the recorder for policy outputs. The independent audit
attests wire rows, order, actions and outcomes, not network probabilities.
"""
from hashlib import sha256

import numpy as np

from anchor_memory import LENGTH, Memory, _check, _logs


NATIVE_SHA256 = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
ARENA_SHA256 = 'f074ad15e6cab1585301b8f424f8412d2fe3bc076454efc6d681746f1c3792ed'


def enable_order(native_bytes, arena_bytes):
    """Pure source transform for sealed packages. Fail closed on recorder drift."""
    original = b'record_order=paired_actor is not None,'
    _check(sha256(native_bytes).hexdigest() == NATIVE_SHA256
           and sha256(arena_bytes).hexdigest() == ARENA_SHA256
           and native_bytes.count(original) == 2, 'Expected sealed E900/E991 worker')
    return native_bytes.replace(original, b'record_order=True,')


def _menu(step, behavior, width):
    """Return exactly this seat's legal log probabilities, as a temporary view."""
    _check(len(step) == 4 and len(behavior) == 3, 'Expected ordinary compact behavior')
    row, chosen, value, hidden = step
    _check(behavior[2] is hidden and behavior[:2] == (chosen, value)
           and isinstance(hidden, np.ndarray) and hidden.dtype == np.dtype('<f4')
           and hidden.shape == (width,) and hidden.strides == (4,)
           and np.isfinite(hidden).all(), 'Expected original pre-action memory')
    owner = hidden.base
    legal, move = int(row[1]), int(row[2])
    _check(isinstance(owner, np.ndarray) and owner.ndim == 2 and owner.dtype == hidden.dtype
           and owner.flags.c_contiguous and owner.strides == (4*owner.shape[1], 4)
           and 0 <= move < legal <= owner.shape[1]-1-width,
           'Detached or incompatible arena score frame')
    padded = owner.shape[1]-1-width
    # Compute indices only. Never access raw pointers or extend a view's bounds.
    index, offset = divmod(hidden.ctypes.data-owner.ctypes.data, owner.strides[0])
    _check(0 <= index < len(owner) and offset == 4*(padded+1),
           'Wrong hidden offset in score frame')
    frame = owner[index]
    _check(frame[padded] == value and np.isfinite(value) and frame[move] == chosen
           and np.isneginf(frame[legal:padded]).all(), 'Inconsistent arena score frame')
    return frame[:legal]


class _Tape:
    """A slice-only adapter. Memory verifies chronology before requesting blocks."""
    def __init__(self, seq, tape, width):
        self.seq, self.tape, self.width = seq, tape, width
        self.prior_counts = getattr(tape, 'prior_counts', None)

    def __len__(self):
        return len(self.tape)

    def __getitem__(self, block):
        _check(isinstance(block, slice) and block.step is None and block.start >= 0
               and block.start % LENGTH == 0 and block.stop == block.start + LENGTH,
               'Expected one selected anchor block')
        return [(*step, _menu(step, self.seq.behavior[i], self.width))
                for i, step in enumerate(self.tape[block], block.start)]


def accept(memory, update, policy, sequences, trajectories, sim, results, verdicts):
    """Return a new Memory. Never publish this generation during the current update."""
    # Recovered tape IDs refer to the retry subset. The final merged array
    # determines global deal and seat positions. Memory verifies all entries.
    tapes = [_Tape(seq, tape, memory.width)
             for seq, tape in zip(sequences, trajectories, strict=True)]
    return memory.accept(update, policy, sequences, tapes, sim, results, verdicts)


def restore(payload, digest, *, lineage, cursor, seed, width, games=432, keep=16):
    """Require the trusted learner's digest, ancestry and exact completed cursor."""
    memory = Memory.restore(payload, digest, lineage=lineage, cursor=cursor,
                            seed=seed, width=width, games=games, keep=keep)
    for generation in memory.history:
        seen = set()
        for chunk in generation.chunks:
            key = chunk.deal, chunk.seat, chunk.start
            _check(all(type(x) is int for x in key) and key not in seen
                   and 0 <= chunk.deal < games and chunk.seat in (0, 1)
                   and chunk.start >= 0 and chunk.start % LENGTH == 0
                   and 0 < len(chunk.rows) == len(chunk.targets) <= LENGTH,
                   'Invalid or duplicate historical block')
            seen.add(key)
            hidden = np.frombuffer(chunk.hidden, dtype='<f4')
            _check(hidden.shape == (width,) and np.isfinite(hidden).all()
                   and (chunk.start or not hidden.any()), 'Invalid historical memory')
            voluntary = False
            for raw, target in zip(chunk.rows, chunk.targets, strict=True):
                row = np.frombuffer(raw, dtype='<i2')
                board, legal = map(int, row[:2])
                _check(board > 0 and legal > 0 and len(row) == 52+32*board+36*legal
                       and tuple(row[2:5]) == (-1, 0, chunk.seat)
                       and (row[53+32*board::36] > 0).all(), 'Invalid historical observation')
                _logs(np.frombuffer(target, dtype='<f4'), legal)
                voluntary |= legal > 1
            _check(voluntary, 'Historical block contains no choices')
    return memory
