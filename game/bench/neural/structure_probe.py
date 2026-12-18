"""Offline structural ablations on aligned acting-seat rows from restore.frames.

Keep compact captions, prices, subroutine facts and scalar state throughout.
The three treatments are A (links), B (faces) and C (server history).
The component arms deliberately split the current and previous links, and
observed visits from the full policy's memory of unresolved stops.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from distill import epoch
from memory_drift import fingerprint
from model import load, schema
from panel import digest
from restore import prepare, replay, restored

from input_probe import parts


_LINKS = ('links_now', 'links_previous')
_FACES = ('face_flags', 'traversal')
_HISTORY = ('visits', 'stops')
_ARMS = {
    'compact': (),
    **{name: (name,) for name in _LINKS}, 'links': _LINKS,
    **{name: (name,) for name in _FACES}, 'faces': _FACES,
    **{name: (name,) for name in _HISTORY}, 'history': _HISTORY,
    'links_faces': _LINKS + _FACES,
    'links_history': _LINKS + _HISTORY,
    'faces_history': _FACES + _HISTORY,
    'structure': _LINKS + _FACES + _HISTORY,
}
GROUPS = tuple(_ARMS)


def variant(frame, group):
    """Return one packed student row. Callers keep their own recurrent histories.

    restore.frames has already checked the visible prefixes, menu alignment,
    actor and absence of labels. Only the prefix up through zone 17 shares
    addresses across projections. Full-only history facts stay out of the row.
    """
    if group not in _ARMS:
        raise ValueError('Unknown structural group')
    if group == 'compact':
        return frame.small
    fields = _ARMS[group]
    dest = frame.small.copy()
    _, rich, menu = parts(frame.full)
    _, board, actions = parts(dest)
    n = frame.prefix
    zone = board[:n, 1]
    server = zone == 14
    face = (zone >= 3) & ~server

    if 'face_flags' in fields:
        # Agenda counters, live properties, usage, installation, suppression,
        # advancement threshold, host state and selections. Keep compact
        # print, subtype, focus, root age and both relationship pointers.
        cells = np.ix_(face, [11, 12, 13, 14, 16, 18, 19, 22, 26, 27, 28, 29, 30, 31])
        board[cells] = rich[cells]
    if 'traversal' in fields:
        cells = np.ix_(server, [15, 27, 28, 29, 30, 31])
        board[cells] = rich[cells]
    if 'visits' in fields:
        board[:n][server, 16:18] = rich[:n][server, 16:18]
    if 'stops' in fields:
        board[:n][server, 18] = rich[:n][server, 18]

    if 'links_previous' in fields:
        # This is the last observed choice of this seat, even after omitted
        # Continues. Never take zone 22 directly from this frame's full row.
        previous = frame.previous
        last = np.flatnonzero(board[:, 1] == 22)
        if (len(last) != int(previous is not None) or
                (len(last) and (previous[1] != 22 or previous[3] != board[last[0], 3]))):
            raise ValueError('Misaligned previous action')
        if previous is not None:
            # Historical coordinates are values, never current board addresses.
            board[last[0], [0, 4, 5]] = previous[[0, 4, 5]]

    if 'links_now' not in fields:
        return dest
    # The compact access placeholder may coincide numerically with a completely
    # different full focus. Replace it and every menu reference together.
    focus = rich[n:n + 1] if len(rich) > n and rich[n, 1] == 18 else rich[n:n]
    old = int(len(board) > n and board[n, 1] == 18)
    if (board[:, 20:22] > n).any() or (menu[:, 2:4] > n + len(focus)).any():
        raise ValueError('Link would alias a replaced access or a non-face row')
    board[:n][face, 15] = rich[:n][face, 15]
    columns = [0, 2, 3, 24, 25]
    actions[:, columns] = menu[:, columns]
    if old == len(focus):
        board[n:n + old] = focus
        return dest
    count = len(board) - old + len(focus)
    dest[0] = count
    return np.concatenate((dest[:52], board[:n].ravel(), focus.ravel(), board[n + old:].ravel(),
                           actions.ravel(), np.full(count, -1, np.int16)))


@torch.inference_mode()
def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    files = fingerprint(args.trace, args.checkpoint)
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval().requires_grad_(False)
    data, counts = prepare(net, replay(args), args.forced_passes)
    result = {}
    for group in args.groups:
        score = epoch(net, (restored(history, group, variant) for history in data))
        if any(score[seat]['decisions'] != c['voluntary'] for seat, c in counts.items()):
            raise ValueError('Missing decisions')
        result[group] = score
    if files != fingerprint(args.trace, args.checkpoint):
        raise ValueError('Replay inputs changed')
    print(json.dumps(dict(**files, experiment=digest(Path(__file__)), games=args.games,
                          bypass=args.forced_passes, counts=counts, groups=result,
                          torch=str(torch.__version__))), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--games', type=int, default=12)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--groups', nargs='+', choices=GROUPS, default=GROUPS)
    p.add_argument('--forced-passes', action='store_true')
    p.set_defaults(access_links=True)
    run(p.parse_args())
