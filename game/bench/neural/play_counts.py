"""E734. Count actual Runner title-games before PPO shuffles seat trajectories."""
import numpy as np

import play_prior


def measure(sequences):
    """One opportunity per (Runner history, title), regardless of copies or targets.

    arena._record stores the sampled index at word 2. Read only menu metadata,
    the typed phase and the first two action columns. Neither result word 3
    nor the post-action training label tail is an input to these counters.
    """
    _, runner, offered, selected = play_prior._training()
    low = runner & (offered >= 100) & (selected < 10)
    games = voluntary = 0
    menus, owners, lengths, choices = [], [], [], []
    for seq in sequences:
        if not seq.rows or len(seq.rows[0]) < 5:
            raise ValueError('Missing seat history')
        seat = int(seq.rows[0][4])
        if seat == 0:
            if any(r[4] != 0 for r in seq.rows):
                raise ValueError('Mixed seat history')
            continue
        # Compact 9, bench/rust/tensor.ts pack(): four header words, 48
        # state, 32 per board row, 36 per legal option, one label per board.
        for row in seq.rows:
            if row.ndim != 1 or row.dtype != np.int16 or len(row) < 52 or row[4] != 1:
                raise ValueError('Expected compact Runner history')
            b, n, choice = int(row[0]), int(row[1]), int(row[2])
            if b < 1 or not 0 <= choice < n or len(row) != 52+33*b+36*n:
                raise ValueError('Invalid compact menu or selection')
            if n == 1:
                continue
            voluntary += 1
            # Same timing predicate as PlayPrior, with the four-word header.
            if row[5] == 1 and row[7] == 2 and row[28] == 0:
                menus.append(row[52+32*b:-b].reshape(n, 36)[:, :2])
                owners.append(games)
                lengths.append(n)
                choices.append(choice)
        games += 1

    result = dict(games=games, voluntary=voluntary, main=len(menus), play_menus=0,
                  offered=0, selected=0, low_offered=0, low_selected=0)
    if not menus:
        return result
    # Flatten only main menu id/kind pairs. No loop over legal options.
    ids, kinds = np.concatenate(menus).T
    play = kinds == 4
    if ((kinds <= 0).any() or (ids < 0).any() or (ids >= len(runner)).any()
            or not runner[ids[play]].all()):
        raise ValueError('Invalid legal menu or Runner play')
    owners = np.asarray(owners)
    starts = np.cumsum(lengths) - lengths
    picks = starts + choices
    chosen = play[picks]
    seen = np.zeros((games, len(runner)), dtype=bool)
    taken = np.zeros_like(seen)
    seen[np.repeat(owners, lengths)[play], ids[play]] = True
    taken[owners[chosen], ids[picks[chosen]]] = True
    result.update(play_menus=int(np.logical_or.reduceat(play, starts).sum()),
                  offered=int(seen.sum()), selected=int(taken.sum()),
                  low_offered=int(seen[:, low].sum()), low_selected=int(taken[:, low].sum()))
    return result
