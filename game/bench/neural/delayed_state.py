"""E1295. Capture changes after the immediate effect of a Runner opening.

Run delayed_state.py SLOT with CUDA hidden in the operator game directory.
--pilot checks the 24 original pairs on slot 0 and never publishes. Use
only the pinned E1238 and E1264 tapes. No model calls, new policy draws
or hidden labels enter any window.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import plan_actions as visible
from span_window import _bind


CHANGES = (5, 6, 7, 9, 10, 12, 13, 14, 15, 17, 18, 20, 21, 23)
PINS = (
    ('8d1f771d278c4b1aebfd3cc0a1eabbccda35ccca23e5a73a3f7968c1dd1503e7',
     '9f3b4fdac391c5727d8d12450bf126ca88426f84af8ee90e39cce94d77cf6095'),
    ('62b7df8a03f44b4f1ccf76063051f99595cfb490717792a93ad4181171408013',
     '1409e5462a2dd5c9c4d3fb3944748cc0c016e78c20c1b5009bdd82b366301881'),
    ('fb5fe004144dc72f2ae82c14bf8a98d8defe49e8409a38347b0e9b70515d997c',
     '9d77668163f9177397e096e1777e07ab4bb2624a3d87752b3129b159a5505d1a'),
    ('057e267bf2c613430da673f58eb00b05bfd0896a4a758a8b4b3ff1eedaa87b8f',
     'de693ff31685fb0cbc53a1fac1b294bcc71761a7b8bd700cfd9413ce20f61f73'),
)


def windows(n):
    shape = (n, 2, 3)
    return dict(states=np.zeros((*shape, len(CHANGES)), np.int16),
                seen=np.zeros(shape, bool), turns=np.zeros(shape, np.int16),
                ticks=np.zeros(shape, np.int32))


class Decisions(visible.Decisions):
    """Index actual later openings, even if a round has no voluntary main."""

    def __init__(self, roots, targets):
        super().__init__(roots, targets)
        self.frames = windows(len(roots))

    def observe(self, i, arm, tick, item, choice, digest):
        super().observe(i, arm, tick, item, choice, digest)
        root = self.roots[i]
        if root is None or tick <= root['tick'] or item['side'] != 'runner':
            return
        here = self.frames
        seen = here['seen'][i, arm]
        if seen[2]:
            return
        row = np.frombuffer(item['row'], dtype='<i2')
        state = row[4:52]
        # The immediate response may be a singleton or a non-main prompt.
        # Keep it even when it is itself the next turn's opening.
        turn = int(state[2])
        slots = [] if seen[0] else [0]
        if row[1] > 1 and visible.main_menu(state) and turn > root['turn']:
            if not seen[1]:
                slots.append(1)
            elif turn > here['turns'][i, arm, 1]:
                slots.append(2)
        if not slots:
            return
        b, a = map(int, row[:2])
        require(b > 0 and a > 0 and row.size == 52+33*b+36*a and 0 <= choice < a
                and row[2] == -1 and row[3] == 0 and np.all(row[-b:] == -1)
                and state[0] == 1 and turn >= root['turn'], 'Unexpected or privileged Runner frame')
        for slot in slots:
            key = i, arm, slot
            here['states'][key] = state[list(CHANGES)]
            here['turns'][key] = turn
            here['ticks'][key] = tick
            here['seen'][key] = True

    def finish(self):
        data = super().finish()
        frames = self.frames
        # Only called after replay has checked both full terminal traces.
        frames['terminal'] = data['active'][:, None, None] & ~frames['seen']
        verify(frames, data, self.roots)
        return data, frames


def verify(frames, data, roots):
    seen, terminal = frames['seen'], frames['terminal']
    active = data['active']
    require(np.array_equal(terminal, active[:, None, None] & ~seen)
            and not seen[~active].any() and not (seen[:, :, 1:] & ~seen[:, :, :-1]).any(),
            'Inconsistent opening coverage')
    require(not any(frames[k][~seen].any() for k in ('ticks', 'turns', 'states')),
            'Values on absent observations')
    ticks, turns = frames['ticks'], frames['turns']
    start = np.asarray([r['tick'] if r else 0 for r in roots])[:, None]
    clock = data['state'][:, 2, None]
    immediate, one, two = seen.transpose(2, 0, 1)
    i, j, k = ticks.transpose(2, 0, 1)
    a, b, c = turns.transpose(2, 0, 1)
    require(not (immediate & ((i <= start) | (a < clock))).any()
            and not (one & ((j < i) | (b < a) | (b <= clock))).any()
            and not (two & ((k <= j) | (c <= b))).any(), 'Invalid window order')
    same = one & (i == j)
    states = frames['states']
    require(np.array_equal(states[:, :, 0][same], states[:, :, 1][same])
            and (a[same] == b[same]).all(), 'Different observations at one tick')
    require(np.array_equal(terminal[:, :, 1], data['ended'])
            and np.array_equal(one & (b == clock+1), data['reached']), 'Unmatched E1262 opening')


def sources(folder, slot, pilot=False):
    import plan_repeat_report as report

    path, seed, roots, arms = visible.tapes(folder, slot, pilot)
    original = None if pilot else visible.read(folder, slot, report.score.PINS[slot])
    yield path, seed, roots, arms, original
    if pilot:
        return
    for draw, pin in enumerate(PINS[slot], start=1):
        where = report.repeat.directory(folder, slot, draw)
        files = report.evidence(where, slot, draw, pin)
        require(regular(path).read_bytes() == regular(where/'work.json').read_bytes(), 'Changed work')
        new, later = report.repeat.audited(where, visible.N, roots, arms)
        raw = visible.checked(where/'observed.npz', files['observed.npz'])
        with np.load(BytesIO(raw), allow_pickle=False) as values:
            observed = {k: values[k] for k in values}
        visible.validate(observed, new)
        require(all(np.array_equal(observed[k], original[k]) for k in
                    ('active', 'state', 'actions', 'kinds', 'before')), 'Changed opening across draws')
        yield path, seed, new, later, observed


def opening(data):
    return dict(active=data['active'], kinds=data['kinds'], root=data['state'][:, CHANGES],
                turn=data['state'][:, 2])


def outcomes(arms):
    return np.asarray([[e['winner'] == 'runner' for e in a['ends']] for a in arms], np.int8).T


def artifact(folder, slot):
    return folder/f'delayed-state-e1295-{slot}.npz'


def read(folder, slot, pin):
    """Axes are draw (original, 1, 2), registration, A/B, window, resource.

    The windows are first subsequent Runner observation and first voluntary
    main of each of the next two distinct rounds with such a choice. Keep
    terminal and seen separate. Neither applies without an opening. Wins
    cover the entire schedule including games without an opening.
    """
    require(type(slot) is int and slot in range(4), 'Invalid slot')
    folder = Path(folder)
    raw = visible.checked(artifact(folder, slot), pin)
    with np.load(BytesIO(raw), allow_pickle=False) as values:
        require(values['slot'].item() == slot and str(values['actor']) == visible.ACTOR
                and values['sources'].tolist() == [visible.PINS[slot], *PINS[slot]]
                and tuple(values['changes']) == CHANGES, 'Wrong delayed sources')
        data = {k: values[k] for k in values if k not in ('slot', 'actor', 'sources', 'changes')}
    empty = windows(visible.N)
    empty['terminal'] = empty['seen']
    for d, (_, _, roots, arms, observed) in enumerate(sources(folder, slot)):
        expected = opening(observed)
        require(set(data) == set(empty) | set(expected) | {'wins'} and all(
            data[k].dtype == x.dtype and np.array_equal(data[k], x) for k, x in expected.items()),
            'Changed root features')
        require(data['wins'].dtype == np.int8 and data['wins'].shape == (3, visible.N, 2)
                and np.array_equal(data['wins'][d], outcomes(arms)), 'Changed winners')
        require(all(data[k].dtype == x.dtype and data[k].shape == (3, *x.shape)
                    for k, x in empty.items()), 'Wrong delayed table')
        verify({k: data[k][d] for k in empty}, observed, roots)
    return data


def capture(slot, pilot=False):
    from model import CHANGES as fields

    folder = Path('.neural').absolute()
    require(folder.resolve(strict=True) == folder and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and os.environ.get('TRACE7_WIRE_LISTS', '0') != '1'
            and fields == CHANGES, 'Expected CPU and matching inputs')
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    output = artifact(folder, slot)
    require(pilot or not os.path.lexists(output), 'Delayed capture already exists')
    replay = _bind(visible.replay, Decisions=Decisions)
    rows = []
    for path, seed, roots, arms, expected in sources(folder, slot, pilot):
        data, frames = replay(path, seed, roots, arms, slot)
        if expected is not None:
            require(all(np.array_equal(data[k], expected[k]) for k in expected), 'Changed action evidence')
        rows.append(dict(**frames, wins=outcomes(arms)))
    result = opening(data) | {k: np.stack([frame[k] for frame in rows]) for k in rows[0]}
    stats = dict(slot=slot, games=len(roots), draws=len(rows), roots=int(result['active'].sum()),
                 seen=result['seen'].sum((0, 1, 2)).tolist(), pilot=pilot)
    if not pilot:
        buf = BytesIO()
        np.savez_compressed(buf, slot=slot, sources=[visible.PINS[slot], *PINS[slot]],
                            actor=visible.ACTOR, changes=CHANGES, **result)
        raw = buf.getvalue()
        with output.open('xb') as destination:
            destination.write(raw)
        stats['sha256'] = sha256(raw).hexdigest()
        read(folder, slot, stats['sha256'])
    print(json.dumps(stats), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int, choices=range(4))
    cli.add_argument('--pilot', action='store_true')
    capture(**vars(cli.parse_args()))
