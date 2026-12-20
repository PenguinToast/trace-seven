"""Two voluntary steps before bootstrapping, then ordinary .8 actor credit.

Run two_step_credit.py .neural/td-e632 from game/ for the E635 diagnostic.
That offline estimate uses the archived gradients of the final policy layer.
The learner never reads the diagnostic data or its outcomes.
"""
from hashlib import sha256
import json
import math
import re

import numpy as np


SIDES = ('corp', 'runner')
TAIL = .8


def require(ok, message):
    if not ok:
        raise ValueError(message)


def _seat(seq):
    n = len(seq.rows)
    require(n and type(seq.result) is int and seq.result in (-1, 1) and seq.value_weights is None
            and seq.behavior is not None and len(seq.behavior) == n
            and all(isinstance(x, np.ndarray) and x.shape == (n,) and x.dtype == np.float32
                    for x in (seq.returns, seq.advantages)), 'Incomplete seat trajectory')
    header = np.asarray([row[:5] for row in seq.rows])
    require(header.shape == (n, 5) and header.dtype.kind in 'iu'
            and header[0, 4] in (0, 1) and np.all(header[:, 4] == header[0, 4])
            and np.all(header[:, 2] >= 0) and np.all(header[:, 2] < header[:, 1])
            and not header[:-1, 3].any() and header[-1, 3] == seq.result,
            'Bad side, selected action or result')
    use = header[:, 1] > 1
    ordinary = np.empty_like(seq.advantages)
    targets = np.empty_like(seq.returns)
    shifted = seq.advantages.copy()
    actor = critic = following = seq.result
    for i in reversed(range(n)):
        value = seq.behavior[i][1]
        require(-1 <= value <= 1, 'Invalid pre-action value')
        advantage = actor - value
        ordinary[i], targets[i] = advantage, critic
        if use[i]:
            # A'_t = V_(t+1) - V_t + A_(t+1). Carry the ordinary,
            # unrounded target at t+1. Propagating A' would change the
            # entire horizon. The final two choices both target the result.
            shifted[i] = following - value
            following = actor
            actor = value + TAIL * advantage
            critic = value + .95 * (critic - value)
    require(np.array_equal(ordinary, seq.advantages) and np.array_equal(targets, seq.returns),
            'Expected ordinary .8 actor and .95 critic credit')
    same = shifted == seq.advantages
    shifted[same] = seq.advantages[same]  # Preserve signed zeros in rollout digests.
    return int(header[0, 4]), use, shifted


def adjust(sequences, games, *, results, runner_only=False):
    """Replace only the prepared actor arrays after all complete seat pairs pass."""
    require(type(games) is int and games > 0 and len(results) == games and len(sequences) == 2*games
            and len({id(s) for s in sequences}) == 2*games, 'Missing or repeated seat history')
    original, replacements = [], []
    totals = {side: dict(rows=0, voluntary=0, active_games=0, changed=0, flips=0,
                         base_squared=0., shifted_squared=0., delta_squared=0.) for side in SIDES}
    hashes = {side: (sha256(), sha256()) for side in SIDES}
    for i, seq in enumerate(sequences):
        side, use, alternative = _seat(seq)
        if runner_only and side == 0:
            # Side comes from the observation, independent of seat order.
            # Retain even the sign of zero in the original actor input.
            alternative = seq.advantages
        game = i // 2
        if i % 2:
            require(sequences[i-1].rows[0][4] != side and sequences[i-1].result == -seq.result,
                    'Incomplete seat pair')
        require(results[game].get('i', game) == game
                and results[game].get('winner') == SIDES[side if seq.result == 1 else 1-side],
                'Wrong game order or result')
        original.append(seq.advantages)
        replacements.append(alternative)
        base, new = seq.advantages[use].astype(float), alternative[use].astype(float)
        delta = new - base
        row = totals[SIDES[side]]
        row['rows'] += len(use)
        row['voluntary'] += len(base)
        row['active_games'] += int(len(base) > 0)
        row['changed'] += int(np.count_nonzero(delta))
        row['flips'] += int(np.count_nonzero(base * new < 0))
        row['base_squared'] += float(base @ base)
        row['shifted_squared'] += float(new @ new)
        row['delta_squared'] += float(delta @ delta)
        header = np.asarray([game, side, len(use)], dtype='<i4')
        for digest, array in zip(hashes[SIDES[side]], (seq.advantages, alternative), strict=True):
            digest.update(header)
            digest.update(use)
            digest.update(np.asarray(array, dtype='<f4', order='C'))
    for side, (base, new) in hashes.items():
        totals[side].update(base_sha256=base.hexdigest(), shifted_sha256=new.hexdigest())
    for seq, replacement in zip(sequences, replacements, strict=True):
        seq.advantages = replacement
    info = dict(games=games, tail_lambda=TAIL, **totals)
    if runner_only:
        info['scope'] = 'runner'
    return original, info


def check(update, *, runner_only=False):
    """Validate a completed update and return the ordinary PPO input digest."""
    def digest(x):
        return isinstance(x, str) and bool(re.fullmatch('[0-9a-f]{64}', x))

    info = update.get('two_step_credit')
    expected = {'games', 'tail_lambda', *SIDES}
    if runner_only:
        expected.add('scope')
    require(type(info) is dict and info.keys() == expected and (not runner_only or info['scope'] == 'runner')
            and info['tail_lambda'] == TAIL and update.get('teacher_free') is True
            and type(update.get('games')) is type(info['games']) is int and update['games'] == info['games'] > 0
            and type(update.get('decisions')) is int
            and not {'runner_critic', 'robust_actor', 'decision_critic', 'uncertainty_gae', 'paired_actor',
                     'runner_trace', 'second_value', 'actor_mix', 'pump_advantage'} & update.keys(),
            'Wrong two-step treatment')
    counts = ('rows', 'voluntary', 'active_games', 'changed', 'flips')
    energies = ('base_squared', 'shifted_squared', 'delta_squared')
    for side in SIDES:
        row = info[side]
        require(type(row) is dict and row.keys() == {*counts, *energies, 'base_sha256', 'shifted_sha256'}
                and all(type(row[k]) is int and row[k] >= 0 for k in counts)
                and all(type(row[k]) is float and 0 <= row[k] and math.isfinite(row[k]) for k in energies),
                'Incomplete two-step receipt')
        n, active, changed = row['voluntary'], row['active_games'], row['changed']
        # A' - A = .2 * A_next, so its absolute size is at most .4
        # plus the rounding of two FP32 advantages.
        require(active <= info['games'] <= row['rows'] and n <= row['rows'] and (active > 0) == (n > 0)
                and row['flips'] <= changed <= n-active
                and max(row['base_squared'], row['shifted_squared']) <= 4*n
                and row['delta_squared'] <= changed * (.4+1e-6)**2
                and digest(row['base_sha256']) and digest(row['shifted_sha256'])
                and (row['base_sha256'] != row['shifted_sha256']) == (changed > 0) == (row['delta_squared'] > 0),
                'Inconsistent two-step receipt for '+side)
    if runner_only:
        corp = info['corp']
        require(corp['changed'] == 0 and corp['base_sha256'] == corp['shifted_sha256']
                and corp['base_squared'] == corp['shifted_squared'], 'Changed Corp actor credit')
    require(sum(info[s]['voluntary'] for s in SIDES) == update['decisions'], 'Incomplete decision coverage')
    raw, actual = update.get('baseline_behavior_sha256'), update.get('behavior_sha256')
    require(digest(raw) and digest(actual) and (raw != actual) == any(info[s]['changed'] for s in SIDES),
            'Wrong two-step input digests')
    return raw


def diagnostic(folder, key):
    """Reuse the E635 split, normalized directions and paired cluster draws."""
    import terminal_direction as td
    raw = (folder/f'td-{key}.json').read_bytes()
    prior = json.loads((folder/f'direction-{key}.json').read_bytes())
    require(sha256(raw).hexdigest() == td.PINS[key] == prior['source'], 'Unknown decomposition')
    parts, outcomes = folder/f'td-{key}.npz', folder/f'outcome-{key}.npz'
    require(sha256(parts.read_bytes()).hexdigest() == json.loads(raw)['archive']
            and sha256(outcomes.read_bytes()).hexdigest() == prior['scores'], 'Changed scores')
    with np.load(parts, allow_pickle=False) as data, np.load(outcomes, allow_pickle=False) as held:
        ids, g = data['ids'], data['grad']
        y = held['scores']
        require(held['source'].item() == td.PINS[key] and tuple(data['lags']) == td.LAGS
                and tuple(data['jumps']) == td.JUMPS and tuple(data['seats']) == SIDES, 'Wrong table layout')
    ordinary = g.sum((3, 4))
    # .8 A' = A - .2 delta_0. The unit-vector scorer cancels the .8.
    # The third column is a sensitivity check only. Halving a nonterminal
    # first jump would imply a negative weight on the next forecast.
    columns = ('ordinary', 'two_step', 'half_first_nonterminal')
    variants = np.stack([ordinary, ordinary-.2*g[:, :, :, 0].sum(3),
                         ordinary-.5*g[:, :, :, 0, :3].sum(3)], axis=3)
    report = {}
    for i, seat in enumerate(SIDES):
        fits = td.score(np.tile(ids, 2), variants[:, :, i].reshape(-1, len(columns), td.WIDTH),
                        y[:, :, i].reshape(-1, td.WIDTH))
        require(fits['gae'] == prior['seats'][seat]['gae'], 'Changed original E635 direction')
        report[seat] = {k: fits[n] for k, n in zip(columns, td.ARMS, strict=True)}
    return report


if __name__ == '__main__':
    import argparse
    from pathlib import Path
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    root = parser.parse_args().folder
    print(json.dumps({key: diagnostic(root, key) for key in 'ab'}, allow_nan=False))
