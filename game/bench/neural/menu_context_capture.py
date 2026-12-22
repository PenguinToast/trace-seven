"""E1330. Rebuild visible main menus without changing the archived policy.

From operator game/ run menu_context_capture.py after plan_features.py.
Coordinates are restricted to the prior E1232 and E1238 tapes. Neither
a hidden label nor the recorded move is retained as a feature.
"""
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require, regular
import draw_adjustment as panel
import plan_features
import plan_fit

FILE = 'menu-context-e1330.npz'
STATES = (2, *range(5, 24), *range(28, 32))
ACTIONS = (1, 4, 5, 6, 8, 9, 12, 13, 14, 15, 16, 20, 24, 25)


def links(row):
    b, a = map(int, row[:2])
    require(len(row) == 52+33*b+36*a and b > 0 and a > 1 and row[4] == 1
            and row[3] == 0 and (row[-b:] == -1).all(), 'Bad visible row')
    board = row[52:52+32*b].reshape(b, 32)
    moves = row[52+32*b:-b].reshape(a, 36)
    refs = moves[:, 2:4]
    require((refs >= 0).all() and (refs <= b).all(), 'Reference outside observed board')
    # Remove raw offsets and all printed ids. Read only the encoded
    # zones, counters, server summaries and live measurements.
    pieces = board[refs-1, 1:20].copy()
    pieces[refs == 0] = 0
    return moves, np.concatenate([moves[:, ACTIONS], pieces.reshape(a, -1)], axis=1)


def slot_rows(folder, slot, histories):
    from plan_actions import read
    from plan_repeat_report import score
    observed = read(folder, slot, score.PINS[slot])
    raw = regular(folder/f'plan-features-e1232-{slot}.npz').read_bytes()
    require(sha256(raw).hexdigest() == plan_fit.PINS[slot], 'Wrong incumbent features')
    with np.load(BytesIO(raw), allow_pickle=False) as z:
        layout = np.stack([z[k] for k in ('game','step','turn','n','logged')], 1)
    _, _, roots = panel.paired.visible.source(folder, slot)
    states, options, part = [], [], []
    for i, hist in enumerate(histories):
        root = roots[i]
        matched = False
        headers = np.stack([r[:52] for r in hist])
        for j in np.flatnonzero(plan_features.main_menu(headers[:, 4:]) & (headers[:, 1] > 1)):
            row = hist[j]
            state = row[4:52]
            moves, local = links(row)
            index = len(states)
            require(np.array_equal(layout[index], [i, j, state[2], row[1], row[2]]),
                    'Different history from policy features')
            if root and not matched and state[2] == root['turn']:
                require(np.array_equal(state, observed['state'][i])
                        and len(moves) == len(root['scores'])
                        and np.array_equal(moves[root['actions']], observed['actions'][i]),
                        'Different opening from paired play')
                matched = True
                part.append(index)
            states.append(state[list(STATES)])
            options.append(local)
        require(matched == (root is not None), 'Unmatched paired opening')
    require(len(states) == len(layout), 'Missing voluntary main')
    return np.stack(states), np.concatenate(options), np.asarray(part)


def capture(folder):
    import list_gradient as actor
    import turn_capture
    source = turn_capture.source
    out = folder/FILE
    require(folder.resolve(strict=True) == folder and not os.path.lexists(out)
            and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Expected new CPU capture')
    exe = source.EXE.resolve(strict=True)
    actor.actor.pinned(exe, source.ACTOR)
    course, jobs, registration = source.inputs()
    source.validate(source.metadata(course, jobs), registration, source.read(turn_capture.BASE, turn_capture.PIN))
    states, options, parts = [], [], []
    for slot, (_, _, _, _, work, moves, evidence) in enumerate(jobs):
        histories = actor.replay(exe, work, moves, evidence, turn_capture.SIZE)
        state, action, rows = slot_rows(folder, slot, histories)
        del histories
        print('verified', slot, len(state), len(action), len(rows), flush=True)
        parts.append(rows + sum(map(len, states)))
        states.append(state)
        options.append(action)
    actor.actor.pinned(exe, source.ACTOR)
    with out.open('xb') as fp:
        np.savez_compressed(fp, state=np.concatenate(states), actions=np.concatenate(options),
                            roots=np.concatenate(parts))
    print('completed', sha256(out.read_bytes()).hexdigest(), out.stat().st_size, flush=True)


if __name__ == '__main__':
    capture(Path('.neural').resolve())
