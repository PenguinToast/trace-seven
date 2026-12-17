"""Post-game supervision for selected agenda actions and basic runs.

The simulator tracks physical copies and run boundaries. Only the outcomes
of the selected moves arrive here. None of these labels enter policy inputs.
"""
import numpy as np
import torch
from torch import nn
from torch.nn import functional as F


MODES = ('none', 'detached', 'shared')
EVENTS = ('scored', 'stolen', 'access', 'steal')
WEIGHT = .2


def configure(policy, mode, opponent, checkpoint, reset_optimizer, past=None):
    if mode == 'none':
        return None
    if opponent not in ('self', 'past', 'league'):
        raise ValueError('Use milestone supervision only in neural self-play')
    metadata = (checkpoint or {}).get('metadata', {})
    ancestry = metadata.get('teacher_free') if checkpoint else True
    if type(ancestry) is not bool or (past and past.get('metadata', {}).get('teacher_free') is not ancestry):
        raise ValueError('Milestone training requires matching verified player ancestry')
    state = (checkpoint or {}).get('milestones')
    if metadata.get('milestones_mode', 'none') != (state['mode'] if state is not None else 'none'):
        raise ValueError('Missing or mislabeled milestone predictor state')
    return Milestones(policy, mode, state, reset_optimizer)


def attach(indexed, jobs, results):
    """Index by job and seat, then by that seat's prompt clock, including forced prompts."""
    for i, seq in indexed:
        seq.milestones = None
        game, job = results[i], jobs[i]
        if (job.get('practice') or not seq.rows or seq.result not in (-1, 1)
                or game.get('winner') not in ('corp', 'runner') or not game.get('reason')):
            continue
        side = int(seq.rows[0][4])
        seat = ('corp', 'runner')[side]
        if job[seat] != 'net':
            continue
        labels = game.get('milestones', {}).get(seat)
        if labels is None or ((game['winner'] == seat) != (seq.result == 1)):
            raise ValueError('Missing or misaligned milestone outcomes')
        if not labels:
            continue
        targets = np.full((len(seq.rows), 4), -1, dtype=np.int8)
        seen = set()
        for index, first, second in labels:
            if (type(index) is not int or not 0 <= index < len(seq.rows) or index in seen
                    or any(type(v) is not int or v not in (-1, 0, 1) for v in (first, second))):
                raise ValueError('Invalid milestone prompt or event')
            seen.add(index)
            row = seq.rows[index]
            # Verify the chosen v2 move before assigning a possibly delayed
            # outcome. Kind 3 starts a basic run, 4 plays and 5 advances.
            offset = 4 + 48 + int(row[0]) * 32 + int(row[2]) * 36
            if (row[4] != side or row[1] <= 1 or not 0 <= row[2] < row[1]
                    or row[offset+1] not in ((3,) if side else (4, 5))):
                raise ValueError('Milestone does not match the selected voluntary move')
            targets[index, 2*side:2*side+2] = first, second
        seq.milestones = targets


def batch_labels(blocks, length):
    targets = np.full((len(blocks), length, 4), -1, dtype=np.float32)
    for dst, (seq, start) in zip(targets, blocks):
        if seq.milestones is not None:
            part = seq.milestones[start:start+length]
            dst[:len(part)] = part
    # No predictor step, including AdamW decay, for a wholly censored batch.
    return targets.reshape(-1, 4) if (targets >= 0).any() else None


class Milestones:
    def __init__(self, policy, mode, state=None, reset_optimizer=False):
        if mode not in ('shared', 'detached') or not policy.linked or policy.effects is None:
            raise ValueError('Milestone supervision requires a v2 policy with mechanics')
        self.mode = mode
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(17)
            head = nn.Linear(policy.width, 4, device='cpu')
        self.head = head.to(policy.device)
        self.optimizer = torch.optim.AdamW(self.head.parameters(), lr=.001)
        self.totals = torch.zeros((4, 5), dtype=torch.float64, device=policy.device)
        if state is not None:
            if (state['version'] != 1 or state['mode'] != mode or state['events'] != EVENTS
                    or state['weight'] != WEIGHT):
                raise ValueError('Incompatible milestone predictor checkpoint')
            self.head.load_state_dict(state['head'])
            if not reset_optimizer:
                self.optimizer.load_state_dict(state['optimizer'])

    def snapshot(self):
        return dict(version=1, mode=self.mode, events=EVENTS, weight=WEIGHT,
                    head=self.head.state_dict(), optimizer=self.optimizer.state_dict())

    def loss(self, features, targets):
        if self.mode == 'detached':
            features = features.detach()
        scores = self.head(F.layer_norm(features.float(), (features.shape[-1],)))
        labels = torch.from_numpy(targets).to(scores.device)
        valid = labels >= 0
        y = labels.clamp_min(0)
        count = valid.sum(0)
        error = (F.binary_cross_entropy_with_logits(scores, y, reduction='none') * valid).sum(0)
        with torch.no_grad():
            p = scores.sigmoid()
            self.totals += torch.stack([count, y.sum(0), (p * valid).sum(0),
                                        ((p-y).square() * valid).sum(0), error], dim=1)
        # Give each represented seat equal weight despite different rates of
        # running, advancing, and censoring. A missing seat contributes nothing.
        counts = count.view(2, 2).sum(1)
        means = error.view(2, 2).sum(1) / counts.clamp_min(1)
        return WEIGHT * means.sum() / (counts > 0).sum().clamp_min(1)

    def report(self):
        summary = dict(mode=self.mode, weight=WEIGHT)
        for name, (n, positive, pred, brier, error) in zip(EVENTS, self.totals.tolist()):
            summary[name] = dict(choices=int(n), positives=int(positive), prevalence=positive/n if n else None,
                                 prediction=pred/n if n else None, brier=brier/n if n else None,
                                 log_loss=error/n if n else None)
        return summary
