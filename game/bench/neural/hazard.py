"""An auxiliary action-conditioned flatline forecast for self-play training.

This module owns its own optimizer and is never attached to the policy. The
only inputs to the predictor are the selected move's pre-action features.
The outcome supplies the target once the entire game has finished.
"""
import math

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F


MODES = ('none', 'detached', 'shared')
HORIZON = 8
WEIGHT = .2


def configure(policy, mode, opponent, checkpoint, reset_optimizer, past=None):
    if mode == 'none':
        return None
    if opponent not in ('self', 'past', 'league'):
        raise ValueError('Use flatline supervision only in neural self-play')
    ancestry = checkpoint.get('metadata', {}).get('teacher_free') if checkpoint else True
    if type(ancestry) is not bool or (past and past.get('metadata', {}).get('teacher_free') is not ancestry):
        raise ValueError('Flatline training requires matching verified player ancestry')
    state = (checkpoint or {}).get('hazard')
    previous = (checkpoint or {}).get('metadata', {}).get('hazard_mode', 'none')
    if previous != (state['mode'] if state is not None else 'none'):
        raise ValueError('Missing or mislabeled flatline predictor state')
    return Hazard(policy, mode, state, reset_optimizer)


def label(indexed, jobs, results):
    """Mark the last eight voluntary Runner choices before a flatline.

    The time unit is a decision, including the current one. A forced prompt
    neither receives a label nor consumes the horizon. A different ending
    precludes a flatline and therefore counts as a negative.
    """
    for i, seq in indexed:
        job, outcome = jobs[i], results[i]
        seq.hazard = None
        if (job.get('practice') or job['runner'] != 'net' or not seq.rows or seq.rows[0][4] != 1
                or seq.result not in (-1, 1) or outcome.get('winner') not in ('corp', 'runner')
                or not outcome.get('reason')):
            continue
        if ((outcome['winner'] == 'runner') != (seq.result == 1)
                or (outcome['reason'] == 'flatline' and outcome['winner'] != 'corp')):
            raise ValueError('Misaligned Runner outcome for flatline supervision')
        moves = np.flatnonzero(np.fromiter((r[1] > 1 for r in seq.rows), bool, len(seq.rows)))
        targets = np.full(len(seq.rows), -1, dtype=np.int8)
        targets[moves] = 0
        if outcome['reason'] == 'flatline':
            targets[moves[-HORIZON:]] = 1
        seq.hazard = targets


def batch_labels(blocks, length):
    """Slice labels *after* computing the complete-game decision clock."""
    targets = np.full((len(blocks), length), -1, dtype=np.float32)
    for dst, (seq, start) in zip(targets, blocks):
        if seq.hazard is not None:
            part = seq.hazard[start:start+length]
            dst[:len(part)] = part
    # An unlabeled minibatch must not advance even Adam's decay or moments.
    return targets.ravel() if (targets >= 0).any() else None


class Hazard:
    def __init__(self, policy, mode, state=None, reset_optimizer=False):
        if mode not in ('shared', 'detached') or not policy.linked or policy.effects is None:
            raise ValueError('Flatline supervision requires a v2 policy with mechanics')
        self.mode = mode
        # Preserve the RNG state used by policy initialization and sampling.
        # Start with low odds for a relatively rare short-horizon event.
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(17)
            head = nn.Sequential(nn.LayerNorm(policy.width), nn.Linear(policy.width, 1))
            nn.init.constant_(head[-1].bias, math.log(.01 / .99))
        self.head = head.to(policy.device)
        self.optimizer = torch.optim.AdamW(self.head.parameters(), lr=.001)
        self.totals = torch.zeros(5, dtype=torch.float64, device=policy.device)
        if state is not None:
            if (state['version'] != 1 or state['mode'] != mode or state['horizon'] != HORIZON
                    or state['weight'] != WEIGHT):
                raise ValueError('Incompatible flatline predictor checkpoint')
            self.head.load_state_dict(state['head'])
            if not reset_optimizer:
                self.optimizer.load_state_dict(state['optimizer'])

    def snapshot(self):
        return dict(version=1, mode=self.mode, horizon=HORIZON, weight=WEIGHT,
                    head=self.head.state_dict(), optimizer=self.optimizer.state_dict())

    def loss(self, features, targets):
        if self.mode == 'detached':
            features = features.detach()
        scores = self.head(features.float()).squeeze(1)
        labels = torch.from_numpy(targets).to(scores.device)
        valid = labels >= 0
        y = labels.clamp_min(0)
        count = valid.sum()
        error = (F.binary_cross_entropy_with_logits(scores, y, reduction='none') * valid).sum()
        with torch.no_grad():
            p = scores.sigmoid()
            self.totals += torch.stack([count, y.sum(), (p * valid).sum(),
                                        ((p-y).square() * valid).sum(), error.detach()])
        return WEIGHT * error / count

    def report(self):
        n, positive, pred, brier, error = self.totals.tolist()
        return dict(mode=self.mode, horizon=HORIZON, choices=int(n), positives=int(positive),
                    prevalence=positive/n if n else None, prediction=pred/n if n else None,
                    brier=brier/n if n else None, log_loss=error/n if n else None)
