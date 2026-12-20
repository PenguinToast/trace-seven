"""Recover seat-private burn-in streams from two verified E769 Scratch rotations.

From game/ run python -IB bench/neural/natural_prefix.py in the CPU training
environment. No training, inference, network calls, or generated files. The
full replay authenticates every row against a pinned TypeScript receipt.
Only the simulator driver sees historical answers. No callback gets a root,
split flag, opponent observation, outcome or historical action label.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import e769_inputs as source
from native import COMPACT, Manual, SEATS
from native_audit import _verify
from native_replay import drive
from native_resume import _receipt
from natural_subgames import SPLIT


# Pin the original first save, including the ordered TS audit and the
# parent and workload hashes. Do not accept an arbitrary local replacement.
SAVES = dict(a='2bdf4b2b040d351d9d55a8ae61b6f6e8a349d817b3b66e8e48d9c5cc9cb61902',
             b='2a5dcdd79c805c3fac842cdda59ee57b31143af9972254200d15dd7cf4dc7db9')
STANDARD, ORDINARY, GAMES = 161, 430, 432


def candidates():
    """Same half in both rotations, selected before reading moves or results."""
    order = sorted(range(ORDINARY), key=lambda i: digest(f'natural-prefix-v1/{i}'.encode()))
    return frozenset(order[:ORDINARY//2])


def _load(arm):
    require(arm in SAVES and not torch.cuda.is_initialized(), 'Expected CPU replay of E769 A or B')
    raw = (source.ROOT/(arm+'.json')).read_bytes()
    require(digest(raw) == source.PINS[arm] and digest(source.EXE.read_bytes()) == source.SIM
            and digest(source.PARENTS[arm].read_bytes()) == source.HASHES[arm], 'Changed E769 source')
    opening = json.loads(raw)['rounds'][0]
    require(opening['games'] == len(opening['pairs']) == GAMES and opening['parallel'] == 128,
            'Unexpected E769 schedule')
    path = source.ROOT/'graph'/(arm+'-graph')/'0000.json'
    save = path.with_suffix('.pt').read_bytes()
    require(digest(save) == SAVES[arm], 'Changed first E769 checkpoint')
    meta = torch.load(BytesIO(save), weights_only=True, map_location='cpu')['metadata']
    resume = meta['resume']
    require(meta['teacher_free'] is resume['teacher_free'] is True and meta['games'] == GAMES
            and meta['profile'] == 'manual-compact-9-pass' and resume['next_iteration'] == 1
            and resume['workload_sha256'] == source.PINS[arm] and resume['initial_sha256'] == source.HASHES[arm],
            'Changed teacher-free ancestry')
    _receipt(resume['audit'], 0, opening)
    checked = resume['audit']['checked']
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())
    require(audit['streamed'] is True and audit['checked'] == checked
            and audit['replayed'] == audit['disputed'] == [], 'Expected original TS-checked rotation')
    sim = Manual(path, source.EXE, shadow=True)
    require(sim.spec == dict(opening, parallel=384, forced_passes=True, live_ice=True,
                             subroutines=True, captions=True, run_history=True, access_links=True,
                             current_links=True, mode='policy', warmup=0), 'Changed registration or deal')
    return sim, json.loads(path.with_suffix('.choices.json').read_bytes()), checked


class _Prefix:
    """Internal simulator state. Never pass this object to a policy."""
    def __init__(self, keep):
        self.voluntary = self.rows = 0
        self.history = ([], []) if keep else None
        self.root = None

    def observe(self, side, row):
        if self.root is not None:
            return
        # Driver validates the wire. Keep only its private unlabelled bytes.
        require(type(row) is bytes and len(row) >= 104, 'Expected an isolated observation')
        board, actions, picked, reward, seat = COMPACT.unpack_from(row)
        require(board > 0 and actions > 0 and seat in (0, 1) and side == SEATS[seat]
                and len(row) == 2*(52+33*board+36*actions)
                and picked == -1 and reward == 0 and row.endswith(b'\xff\xff'*board),
                'Invalid seat, observation or supervision')
        # Singletons update recurrent memory but use no voluntary-choice
        # budget. The next real menu belongs to the new trajectory.
        if self.voluntary == SPLIT and actions > 1:
            self.root = seat, digest(row)
            return
        self.rows += 1
        self.voluntary += actions > 1
        if self.history is not None:
            self.history[seat].append(row)


def stamp_root(stamp, i, root, streams):
    stamp.update(i.to_bytes(4, 'little'))
    stamp.update(bytes.fromhex(root))
    for stream in streams:
        stamp.update(len(stream).to_bytes(4, 'little'))
        for row in stream:
            stamp.update(len(row).to_bytes(4, 'little'))
            stamp.update(row)


def _reconstruct(sim, choices, checked, assigned, ordinary, consumers):
    games = len(checked)
    require(assigned <= set(range(ordinary)) and ordinary <= games, 'Invalid curriculum slots')
    prefixes = [_Prefix(i in assigned) for i in range(ordinary)]

    def observe(batch):
        for item in batch:
            if item['i'] < ordinary:
                prefixes[item['i']].observe(item['side'], item['row'])

    # No policy callback until the entire rotation verifies, including the
    # suffix and the excluded lesson deals. Drive rejects illegal indices.
    ends, replay_s = drive(sim, choices, observe=observe)
    require(len(ends) == len(sim.digests) == len(sim.trace) == len(choices) == games
            and sim.trace == choices, 'Incomplete historical playback')
    for i, row in enumerate(checked):
        _verify(i, row, ends[i], sim.digests[i])

    selected = [i for i in sorted(assigned) if prefixes[i].root is not None]
    sizes = [0, 0]
    roots = [0, 0]
    stamp = sha256()
    for i in selected:
        prefix = prefixes[i]
        seat, root = prefix.root
        roots[seat] += 1
        stamp_root(stamp, i, root, prefix.history)
        for j, stream in enumerate(prefix.history):
            sizes[j] += len(stream)
            if consumers[j] is not None:
                # The outer scheduler uses i only to route the recurrent
                # slot. A policy consumes just its own rows under no_grad.
                consumers[j](i, tuple(stream))
    return dict(audited=games, eligible=ordinary, assigned=len(assigned), replay_s=replay_s,
                reached=sum(p.root is not None for p in prefixes),
                continued=len(selected), full_deals=ordinary-len(selected),
                assigned_too_short=len(assigned)-len(selected),
                standard=sum(i < STANDARD for i in selected), open=sum(i >= STANDARD for i in selected),
                first_seat=dict(zip(SEATS, roots)), burn_in=dict(zip(SEATS, sizes)),
                singleton_rows=sum(sizes)-SPLIT*len(selected), prefix_sha256=stamp.hexdigest())


def recover(arm, *, corp=None, runner=None):
    """Admit complete candidate prefixes to separate seat-specific sinks.

    A sink gets (deal slot, tuple of original compact observations). No GPU
    inference is performed. Keep this receipt on the simulator side only.
    """
    start = perf_counter()
    assigned = candidates()
    sim, choices, checked = _load(arm)
    result = _reconstruct(sim, choices, checked, assigned, ORDINARY, (corp, runner))
    return dict(arm=arm, split=SPLIT, seconds=perf_counter()-start, **result)


if __name__ == '__main__':
    for label in 'ab':
        print(json.dumps(recover(label), allow_nan=False), flush=True)
