"""Controlled diversity in the frozen training opponent's install decisions."""
import hashlib
import json
import math

import numpy as np
import torch

from model import CATALOG


def assignment(seed, index):
    # Independent of deal, network sampling and optimizer random streams.
    raw = json.dumps([seed, index, 'past-corp-style']).encode()
    return int.from_bytes(hashlib.sha256(raw).digest()[:8], 'little') % 3 - 1


def eligible(job):
    return job['corp'] == 'past' and job['runner'] == 'net' and not job.get('practice')


SITES = ('hq', 'rd', 'archives', 'remote')


def check_ice_style(amount, prior_style, opponent, checkpoint, past):
    if not amount:
        return
    if (not math.isfinite(amount) or amount < 0 or prior_style or opponent not in ('past', 'league')):
        raise ValueError('Use a single finite positive ICE placement style and a frozen neural opponent')
    ancestry = (checkpoint or {}).get('metadata', {}).get('teacher_free')
    if type(ancestry) is not bool or (past or {}).get('metadata', {}).get('teacher_free') is not ancestry:
        raise ValueError('ICE placement requires matching verified player ancestry')


def ice_assignment(seed, index):
    """One exchangeable rank per server class, independent of deal contents and sampler draws."""
    raw = json.dumps([seed, index, 'past-corp-ice']).encode()
    digest = hashlib.sha256(raw).digest()
    order = sorted(range(4), key=lambda j: digest[8*j:8*j+8])
    return tuple(2 * order.index(j) - 3 for j in range(4))


def _visible(row, dims):
    # Never slice from the end. A training row can have a hidden label tail.
    start = 4 + dims['state']
    end = start + int(row[0]) * dims['board']
    return (row[start:end].reshape(-1, dims['board']),
            row[end:end + int(row[1]) * dims['actions']].reshape(-1, dims['actions']))


def _site(action, board):
    if action[4] == -1:  # installing in a new remote
        return 3
    target = int(action[3])
    if 0 < target <= len(board):
        server = board[target-1]
        if server[1] == 14 and server[2] == action[4]:
            # The summary explicitly identifies the site. Don't infer it from
            # a shuffled board position or a remote's numeric suffix.
            for j in range(4):
                if server[10+j]:
                    return j
    return None


class IceStyles:
    """Change only the frozen Corp's conditional distribution of ICE destinations.

    A hand pointer distinguishes copies of the same print. Preserve the probability
    of each copy at each quoted cost, including replacement and payment terms.
    Work on the CPU sampler's log probabilities without another device transfer.
    """
    def __init__(self, pilot, jobs, seed, amount):
        if not math.isfinite(amount) or amount <= 0:
            raise ValueError('Expected a finite positive ICE placement scale')
        if pilot.spec['version'] != 2:
            raise ValueError('ICE placement requires v2 install quotes')
        if any(j[s] not in ('net', 'past') for j in jobs for s in ('corp', 'runner')):
            raise ValueError('ICE placement requires neural self-play')
        self.dims = pilot.spec['dimensions']
        ice = {c['id'] for c in json.loads(CATALOG.read_text(encoding='utf8')) if c['type'] == 'ice'}
        self.ice = np.array([False] + [key in ice for key in pilot.spec['cardIds']])
        self.offsets = [np.array(ice_assignment(seed, j['index'])) * (amount / 3.) if eligible(j) else None
                        for j in jobs]

    def adjust(self, logp, seats, rows):
        result = logp.copy()
        for dst, (i, side), row in zip(result, seats, rows, strict=True):
            offsets = self.offsets[i]
            if (offsets is None or side != 'corp' or row[1] < 2 or row[4] or row[5] or row[7] != 2):
                continue
            board, actions = _visible(row, self.dims)
            groups = {}
            for k in np.flatnonzero((actions[:, 1] == 4) & self.ice[actions[:, 0]]):
                a = actions[k]
                source = int(a[2])
                if not (0 < source <= len(board) and board[source-1, 1] == 5 and board[source-1, 0] == a[0]):
                    continue
                site = _site(a, board)
                if site is not None and np.isfinite(dst[k]):
                    key = source, a[5], a[6], a[7], a[34]  # credits, clicks, install fee, minimum
                    groups.setdefault(key, []).append((k, site))
            for group in groups.values():
                if len(group) < 2:
                    continue
                choices, sites = zip(*group)
                if len(set(sites)) == 1:
                    continue
                idx = list(choices)
                original = dst[idx].astype(np.float64)
                tilted = original + offsets[list(sites)]
                tilted -= tilted.max()
                dst[idx] = tilted - np.logaddexp.reduce(tilted) + np.logaddexp.reduce(original)
        return result


def ice_prevalence(indexed, jobs, seed, spec):
    """Count Runner opportunities and choices from visible menus, also in the control arm."""
    totals = {key: dict(games=0, runner_wins=0, servers={
        site: dict(offered=0, defended=0, chosen=0, chosen_defended=0) for site in SITES}) for key in SITES}
    for i, seq in indexed:
        job = jobs[i]
        if not eligible(job) or not seq.rows or seq.rows[0][4] != 1:
            continue
        ranks = ice_assignment(seed, job['index'])
        group = totals[SITES[ranks.index(3)]]
        group['games'] += 1
        group['runner_wins'] += int(seq.result == 1)
        for row in seq.rows:
            if row[1] < 2 or row[5] != 1 or row[7] != 2 or row[28]:
                continue
            board, actions = _visible(row, spec['dimensions'])
            for k in np.flatnonzero(actions[:, 1] == 3):
                action = actions[k]
                site = _site(action, board)
                if site is None or action[3] <= 0:
                    continue
                cell = group['servers'][SITES[site]]
                defended = int(board[action[3]-1, 5] > 0)
                cell['offered'] += 1
                cell['defended'] += defended
                if k == row[2]:
                    cell['chosen'] += 1
                    cell['chosen_defended'] += defended
    return totals


class CorpStyles:
    """Apply one signed offset per ordinary deal to the frozen Corp only.

    Only own hand plays use print categories. This changes neither learner
    scores nor recurrent state. It makes no proposal outside the legal menu.
    """

    def __init__(self, pilot, jobs, seed, amount):
        if not math.isfinite(amount) or amount <= 0:
            raise ValueError('Expected a finite positive training style scale')
        if pilot.spec['version'] not in (1, 2):
            raise ValueError('Check play encoding for this model version')
        classes = {'agenda': 1, 'asset': -1, 'upgrade': -1}
        signs = {c['id']: classes.get(c['type'], 0) for c in json.loads(CATALOG.read_text(encoding='utf8'))}
        self.signs = torch.tensor([0] + [signs[c] for c in pilot.spec['cardIds']],
                                  device=pilot.device, dtype=torch.float32)
        self.offsets = [amount * assignment(seed, job['index']) if eligible(job) else 0. for job in jobs]

    def adjust(self, scores, seats, actions):
        # The network logit buffer may alias a reusable CUDA graph output.
        offsets = scores.new_tensor([self.offsets[i] if side == 'corp' else 0. for i, side in seats])
        return scores + (actions[:, :, 1] == 4) * self.signs[actions[:, :, 0]] * offsets[:, None]


def prevalence(indexed, jobs, seed, spec):
    """Post-game diagnostics. Bucket by the same random assignment even in controls.

    Use the first ordinary Runner action menu each turn, avoiding repeated
    access windows. Count unknown, unadvanced remote roots by observed age
    and protection. Never called in inference.
    """
    dims = spec['dimensions']
    totals = {s: dict(games=0, runner_wins=0, roots={}) for s in (-1, 0, 1)}
    for i, seq in indexed:
        job = jobs[i]
        if not eligible(job) or not seq.rows[0][4]:
            continue
        group = totals[assignment(seed, job['index'])]
        group['games'] += 1
        group['runner_wins'] += int(seq.rows[-1][3] == 1)
        last = None
        for row in seq.rows:
            # encode.ts state columns 2 and 3 are turn and phase.
            if row[7] != 2 or row[6] == last:
                continue
            last = row[6]
            n = int(row[0])
            at = 4 + dims['state']
            board = row[at:at+n*dims['board']].reshape(n, dims['board'])
            protected = set(board[board[:, 1] == 15, 2])
            for piece, truth in zip(board, row[-n:], strict=True):
                if piece[1] != 16 or piece[0] or piece[2] <= 3 or piece[7] or truth < 0:
                    continue
                age = 'older' if piece[17] else 'new'
                key = age + ('_protected' if piece[2] in protected else '_open')
                cell = group['roots'].setdefault(key, dict(agendas=0, total=0))
                cell['total'] += 1
                cell['agendas'] += int(truth)
    return totals
