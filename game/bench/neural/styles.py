"""Controlled diversity in the frozen training opponent's install decisions."""
import hashlib
import json
import math

import torch

from model import CATALOG


def assignment(seed, index):
    # Independent of deal, network sampling and optimizer random streams.
    raw = json.dumps([seed, index, 'past-corp-style']).encode()
    return int.from_bytes(hashlib.sha256(raw).digest()[:8], 'little') % 3 - 1


def eligible(job):
    return job['corp'] == 'past' and job['runner'] == 'net' and not job.get('practice')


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
