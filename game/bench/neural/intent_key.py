"""E1531. Recover a proposed Runner move from current compact-9 evidence.

Compare visible instructions, never board slots, menu indices, labels
or physical card handles. A server is a public destination. For remotes
this describes the board to aim for, not an identity through a shuffle.
"""
from collections import Counter
from hashlib import sha256
import json

from dual_report import require


class Unresolved(Exception):
    pass


def menu(board, actions):
    """One digest per unambiguous legal main action. None means abstain."""
    require(board.ndim == actions.ndim == 2 and board.shape[1] == 32 and actions.shape[1] == 36,
            'Need a compact-9 main menu')
    rows = {i: b for i, b in enumerate(board.tolist(), 1) if 3 <= b[1] <= 18}
    copies = Counter((r[0], r[1]) for r in rows.values() if r[0])
    sites = {}
    for r in rows.values():
        if r[1] == 14:
            central = tuple(r[10:13])
            require(r[2] > 0 and r[2] not in sites and sum(central) <= 1, 'Malformed server')
            if any(central):
                sites[r[2]] = central
            else:
                # Visible ice and root layout, including advancement, age
                # and revealed faces. A newly changed remote may no longer
                # match. Two identical-looking remotes cannot be targeted.
                parts = [(f[1], f[3], f[0], *f[5:11], f[17]) for f in rows.values()
                         if f[2] == r[2] and f[1] in (15, 16)]
                sites[r[2]] = ('remote', r[9], tuple(sorted(parts)))
    counts = Counter(sites.values())

    def site(i):
        if i == 0:
            return None
        if i not in sites or counts[sites[i]] != 1:
            raise Unresolved
        return sites[i]

    def face(ptr, seen=()):
        if not ptr:
            return None
        if ptr not in rows or ptr in seen:
            raise Unresolved
        r = rows[ptr]
        if r[1] == 14:
            return ('server', site(r[2]))
        if not r[0] or copies[r[0], r[1]] != 1 or (r[1] == 17 and not r[20]):
            raise Unresolved
        return (r[0], r[1], site(r[2]), r[3], face(r[20], (*seen, ptr)))

    def identify(a):
        if a[1] in (0, 20, 127) or a[21]:
            return None  # Includes public tie ordinals and unknown kinds.
        try:
            identity = (a[0], a[1], face(a[2]), face(a[3]), site(a[4]), *a[5:21], *a[22:24])
        except Unresolved:
            return None
        return sha256(json.dumps(identity, separators=(',', ':')).encode()).hexdigest()

    keys = list(map(identify, actions.tolist()))
    freq = Counter(keys)
    return [key if freq[key] == 1 else None for key in keys]


def propose(keys, ordinary, ranked):
    require(ordinary != ranked and 0 <= min(ordinary, ranked) and max(ordinary, ranked) < len(keys),
            'Bad alternative')
    return keys[ranked]


def apply(keys, wanted, ordinary, ranked, arm):
    """Named and rank act on exactly the same set of menus."""
    require(arm in ('named', 'rank', 'release'), 'Unknown intervention')
    if wanted is None or keys.count(wanted) != 1:
        return ordinary, 'absent'
    proposed = keys.index(wanted)
    if proposed == ordinary:
        return ordinary, 'ordinary'
    status = 'rank' if proposed == ranked else 'different'
    return dict(named=proposed, rank=ranked, release=ordinary)[arm], status
