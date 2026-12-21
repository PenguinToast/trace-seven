"""E994. Offline replay of audited, historical self-play menus for a policy-only loss.

Request arena.record_menu and record_order in primary AND repaired rollouts.
Use native._prepare_credit(..., anchor_menus=True), then the FINAL report
returned by StreamAudit.finish. The report is a trusted caller input, just
as in the native learner. TS validates observations and answers. Full menu
probabilities come from the trusted sampler. The CPU fixture is available
with CUDA hidden via test_anchor_memory.py --benchmark.

At learner update i draw from the immutable memory through i-1. Build the
successor after verification and publish its payload and digest atomically
with the updated learner, optimizer and RNG. On restart restore the same
cursor and ancestry from a trusted checkpoint, never a separate newer file.
The network sees a seat's ordinary 16-step input with its own *behavior*
memory at the start of the block. Current rewards and historical PPO targets
are absent. This tests retention on old contexts, not a frozen policy on
current trajectories. No live worker or checkpoint format is changed.
"""
from base64 import b64encode, b64decode
from dataclasses import dataclass
from hashlib import sha256
import json
import re

import numpy as np
import torch

import native_audit
import paired_actor
from model import batch_rows, state_width


LENGTH = 16
AGES = 8
PROFILE = 'manual-compact-9-pass'
DIMS = dict(state=48, board=32, actions=36)


def _check(ok, message):
    if not ok:
        raise ValueError(message)


def _hash(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def _encode(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode('ascii')


def _positive(n):
    return type(n) is int and n > 0


def _visible(row, seat):
    b, a = map(int, row[:2])
    _check(b > 0 and a > 0 and row[4] == seat and len(row) == 52 + b*33 + a*36
           and (row[-b:] == -1).all(), 'Expected unlabeled compact-9-pass observation')
    # Remove label tail and reset the two arena fields, including the answer.
    data = row[:-b].copy()
    data[2:4] = -1, 0
    return data.tobytes()


def _logs(menu, width):
    _check(isinstance(menu, np.ndarray) and menu.dtype == np.dtype('<f4')
           and menu.shape == (width,) and np.isfinite(menu).all() and (menu <= 0).all()
           and abs(np.exp(menu.astype(float)).sum()-1) < 1e-5,
           'Expected complete normalized log probabilities')
    return menu.tobytes()


@dataclass(frozen=True)
class Chunk:
    deal: int
    seat: int
    start: int
    hidden: bytes
    rows: tuple[bytes, ...]
    targets: tuple[bytes, ...]


def _capture(seq, tape, deal, seat, start, width):
    steps = tape[start:start+LENGTH]
    initial = steps[0][3]
    _check(isinstance(initial, np.ndarray) and initial.shape == (width,)
           and initial.dtype == np.dtype('<f4') and np.isfinite(initial).all()
           and (start or not initial.any()), 'Wrong pre-action memory')
    rows, targets = [], []
    for i, step in enumerate(steps, start):
        _check(len(step) == 5, 'Need recorded behavior menus')
        row, picked, _, memory, menu = step
        behavior = seq.behavior[i]
        _check(seq.rows[i] is row and behavior[0] == picked and np.array_equal(memory, behavior[2]),
               'Changed accepted behavior')
        rows.append(_visible(row, seat))
        targets.append(_logs(menu, int(row[1])))
        _check(menu[int(row[2])] == picked, 'Chosen log probability differs')
    return Chunk(deal, seat, start, initial.tobytes(), tuple(rows), tuple(targets))


@dataclass(frozen=True)
class Generation:
    update: int
    policy: str
    verdict: str
    chunks: tuple[Chunk, ...]


@dataclass(frozen=True)
class Memory:
    lineage: str
    seed: int
    width: int
    games: int = 432
    keep: int = 16
    cursor: int = 0
    history: tuple[Generation, ...] = ()

    def __post_init__(self):
        _check(_hash(self.lineage) and type(self.seed) is int and 0 <= self.seed < 2**63
               and all(_positive(i) for i in (self.width, self.games, self.keep))
               and type(self.cursor) is int and self.cursor >= 0
               and tuple(g.update for g in self.history) == tuple(range(max(0, self.cursor-AGES), self.cursor))
               and all(_hash(g.policy) and _hash(g.verdict) and len(g.chunks) == self.keep
                       for g in self.history), 'Wrong anchor history or configuration')

    def _pick(self, pool, count, domain):
        # Hash ranking has no dependence on rewards, labels or the trainer's RNG.
        _check(_positive(count) and count <= len(pool), 'Insufficient distinct anchor blocks')
        base = sha256(_encode([self.seed, self.cursor, domain])).digest()
        order = sorted(range(len(pool)), key=lambda i: sha256(base+i.to_bytes(8, 'little')).digest())
        return tuple(pool[i] for i in order[:count])

    def draw(self, update, count, *, pass_index):
        _check(type(update) is int and update == self.cursor and type(pass_index) is int
               and pass_index in (0, 1) and _positive(count), 'Wrong anchor update, count or pass')
        pool = [c for g in self.history for c in g.chunks]
        if not pool:
            return ()
        return self._pick(pool, min(count, len(pool)), 'replay-'+str(pass_index))

    def accept(self, update, policy, sequences, trajectories, sim, results, verdicts):
        """Return next memory only after final TS rows match the full accepted batch."""
        n = self.games
        _check(type(update) is int and update == self.cursor and _hash(policy)
               and len(sequences) == len(trajectories) == 2*n and len(verdicts) == n,
               'Wrong capture update or incomplete rollout')
        native_audit._complete(n, results, sim.trace, sim.digests)
        pool = []
        for j, (result, verdict) in enumerate(zip(results, verdicts, strict=True)):
            native_audit._verify(j, verdict, result, sim.digests[j])
            _check(type(verdict['steps']) is int and type(verdict['passes']) is int
                   and verdict['passes'] >= 0 and verdict['steps']-verdict['passes'] == len(sim.trace[j]),
                   'Wrong accepted trace length')
            pair, tapes = sequences[2*j:2*j+2], trajectories[2*j:2*j+2]
            _check(pair[0].result == (1 if verdict['winner'] == 'corp' else -1)
                   and all(len(tape) == len(seq.rows) for tape, seq in zip(tapes, pair, strict=True)),
                   'Mismatched outcome or tape size')
            paired_actor._verify(pair, tapes, sim.trace[j], sim.digests[j])
            for seat, seq in enumerate(pair):
                for start in range(0, len(seq.rows), LENGTH):
                    if any(r[1] > 1 for r in seq.rows[start:start+LENGTH]):
                        pool.append((2*j+seat, start))
        chunks = tuple(_capture(sequences[i], trajectories[i], i//2, i%2, start, self.width)
                       for i, start in self._pick(pool, self.keep, 'capture'))
        entry = Generation(update, policy, sha256(_encode(verdicts)).hexdigest(), chunks)
        return Memory(self.lineage, self.seed, self.width, self.games, self.keep, update+1,
                      (*self.history, entry)[-AGES:])

    def snapshot(self):
        """Portable offline fixture format. Keep the digest in the trusted learner receipt."""
        def enc(raw):
            return b64encode(raw).decode('ascii')
        groups = [[g.update, g.policy, g.verdict,
                   [[c.deal, c.seat, c.start, enc(c.hidden), list(map(enc, c.rows)), list(map(enc, c.targets))]
                    for c in g.chunks]] for g in self.history]
        payload = _encode(['e994', self.lineage, self.seed, self.width, self.games, self.keep, self.cursor, groups])
        return payload, sha256(payload).hexdigest()

    @classmethod
    def restore(cls, payload, digest, *, lineage, cursor, seed, width, games=432, keep=16):
        _check(isinstance(payload, bytes) and sha256(payload).hexdigest() == digest,
               'Anchor checkpoint changed')
        *header, groups = json.loads(payload)
        _check(header == ['e994', lineage, seed, width, games, keep, cursor], 'Foreign anchor or stale cursor')

        def dec(encoded):
            return b64decode(encoded, validate=True)

        restored = tuple(Generation(index, policy, verdict, tuple(
            Chunk(deal, seat, start, dec(hidden), tuple(map(dec, rows)), tuple(map(dec, targets)))
            for deal, seat, start, hidden, rows, targets in chunks))
            for index, policy, verdict, chunks in groups)
        return cls(lineage, seed, width, games, keep, cursor, restored)


def batch(chunks, net):
    """Copy out to ordinary dense recurrent inputs. Never expose target bytes to forward."""
    _check(chunks and net.spec['version'] == 2 and net.spec.get('profile') == PROFILE
           and all(net.spec['dimensions'][k] == v for k, v in DIMS.items()), 'Wrong anchor profile')
    rows, memories, targets = [], [], []
    for c in chunks:
        _check(len(c.rows) == len(c.targets) and 0 < len(c.rows) <= LENGTH
               and c.seat in (0, 1) and c.start >= 0 and c.start % LENGTH == 0,
               'Invalid anchor block')
        hidden = np.frombuffer(c.hidden, dtype='<f4')
        _check(hidden.shape == (state_width(net),) and np.isfinite(hidden).all(), 'Bad anchor memory')
        memories.append(hidden)
        for raw, target in zip(c.rows, c.targets, strict=True):
            row = np.frombuffer(raw, dtype='<i2')
            b, a = map(int, row[:2])
            _check(b > 0 and a > 0 and len(row) == 52+32*b+36*a and row[4] == c.seat
                   and tuple(row[2:4]) == (-1, 0) and (row[53+32*b::36] > 0).all(),
                   'Unexpected anchor row, answer, label or padding')
            rows.append(row)
            menu = np.frombuffer(target, dtype='<f4')
            _logs(menu, a)
            targets.append(menu if a > 1 else None)
        pad = LENGTH-len(c.rows)
        rows.extend([rows[-1]]*pad)
        targets.extend([None]*pad)
    inputs = batch_rows(rows, net.device, net.spec)
    initial = torch.as_tensor(np.stack(memories), device=net.device)
    fixed = np.zeros(inputs[2].shape[:2], dtype=np.float32)
    valid = np.zeros(len(rows), dtype=bool)
    for i, menu in enumerate(targets):
        if menu is not None:
            fixed[i, :len(menu)] = menu
            valid[i] = True
    _check(valid.any(), 'No voluntary anchor choices')
    return (*inputs, initial), torch.as_tensor(fixed, device=net.device), torch.as_tensor(valid, device=net.device)


def loss(net, chunks):
    """Mean KL(current || behavior) per voluntary menu, as in E848. No optimizer step."""
    inputs, fixed, active = batch(chunks, net)
    logits = net(*inputs, compute_belief=False)[0].float()
    legal = inputs[2][:, :, 1] != 0
    _check(logits.shape == fixed.shape and torch.isfinite(logits[legal]).all()
           and logits[~legal].isneginf().all(), 'Wrong legal anchor logits')
    logp = logits.log_softmax(dim=1)
    delta = logp.masked_fill(~legal, 0.) - fixed
    return ((logp.exp() * delta).sum(1) * active).sum() / active.sum()
