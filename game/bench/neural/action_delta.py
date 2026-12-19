"""E547. Learn a same-seat forecast from the selected move during PPO only.

Call prepare on complete, audited game pairs before splitting them into
recurrent blocks. The targets use the frozen rollout values in both passes.
The head stays outside the policy. The ordinary E428 outcome-loss hook owns
the two backwards, separate gradient clipping and independent AdamW steps.
"""
from copy import deepcopy
from hashlib import sha256
import math


HORIZON = 2
MASK = -3.  # Real differences lie in [-2, 2], including -1 and 0.
WEIGHT = .05
RATE = .001
MODES = ('detached', 'shared')


def require(ok, message):
    if not ok:
        raise ValueError(message)


def targets(values, result):
    """Signed deltas for one game's voluntary decisions of a single seat."""
    import numpy as np
    v = np.asarray(values)
    require(v.ndim == 1 and v.dtype.kind in 'fiu' and np.isfinite(v).all()
            and np.all(np.abs(v.astype(float)) <= 1) and type(result) is int and result in (-1, 1),
            'Expected frozen seat values and a signed outcome')
    future = np.empty(len(v)+HORIZON, dtype=np.float64)
    future[:-HORIZON] = v
    future[-HORIZON:] = result
    return (future[HORIZON:]-future[:-HORIZON]).astype(np.float32)


def label(seq):
    """Validate legal selected indices and seat continuity without reading hidden labels."""
    import numpy as np
    n = len(seq.rows)
    require(n and seq.behavior is not None and len(seq.behavior) == n, 'Incomplete seat trajectory')
    header = np.asarray([row[:5] for row in seq.rows])
    require(header.shape == (n, 5) and header.dtype.kind in 'iu'
            and header[0, 4] in (0, 1) and np.all(header[:, 4] == header[0, 4])
            and np.all(header[:, 2] >= 0) and np.all(header[:, 2] < header[:, 1])
            and not np.any(header[:-1, 3]) and header[-1, 3] == seq.result,
            'Mixed seat, illegal selection or incomplete game')
    voluntary = header[:, 1] > 1
    values = np.asarray([entry[1] for entry in seq.behavior])
    require(values.shape == (n,), 'Misaligned frozen values')
    labels = np.full(n, MASK, np.float32)
    labels[voluntary] = targets(values[voluntary], seq.result)
    return labels


def prepare(sequences, games, *, ordinary=None):
    """One immutable label array per seat, in the original deal order.

    The final two E428 registrations are lessons. They still participate
    in both original PPO passes. Short CPU rehearsals have ordinary games.
    """
    import numpy as np
    if ordinary is None:
        ordinary = 430 if games == 432 else games
    require(type(games) is int and type(ordinary) is int and 0 < ordinary <= games
            and len(sequences) == 2*games and len({id(seq) for seq in sequences}) == len(sequences),
            'Expected distinct paired seat histories')
    staged = []
    counts, filled = [0, 0], [0, 0]
    digest = sha256()
    for j, seq in enumerate(sequences):
        labels = label(seq)
        side = int(seq.rows[0][4])
        if j % 2:
            other = sequences[j-1]
            require(other.rows[0][4] != side and other.result == -seq.result, 'Inconsistent seat pair')
        if j // 2 >= ordinary:
            labels.fill(MASK)
        count = int(np.count_nonzero(labels != MASK))
        counts[side] += count
        filled[side] += min(HORIZON, count)
        digest.update(np.asarray([j//2, side, len(labels)], dtype='<i4'))
        digest.update(labels.astype('<f4', copy=False))
        labels.flags.writeable = False
        staged.append(labels)
    for seq, labels in zip(sequences, staged, strict=True):
        seq.action_delta = labels
    return dict(games=games, ordinary=ordinary, choices=counts, terminal=filled, labels_sha256=digest.hexdigest())


def batch_labels(blocks, length):
    """Match the row order in both _host_batch and Resident.gather."""
    import numpy as np
    require(type(length) is int and length > 0 and len(blocks) > 0, 'Expected nonempty PPO blocks')
    batch = np.full((len(blocks), length), MASK, np.float32)
    for dst, (seq, start) in zip(batch, blocks, strict=True):
        labels = getattr(seq, 'action_delta', None)
        require(labels is not None and len(labels) == len(seq.rows) and 0 <= start < len(labels),
                'Missing action deltas or invalid block')
        values = labels[start:start+length]
        dst[:len(values)] = values
    # No gradient, optimizer step or weight decay for an empty batch.
    return batch.ravel() if np.any(batch != MASK) else None


class ActionDelta:
    """Small training-only readout with no shared parameters or RNG draws."""
    def __init__(self, policy, mode, state=None):
        import torch
        from torch import nn
        require(mode in MODES and policy.linked and policy.effects is not None,
                'Action deltas require a detached or shared v2 mechanics learner')
        self.mode, self.width = mode, policy.width
        with torch.random.fork_rng(devices=[]):
            head = nn.Sequential(nn.LayerNorm(self.width, device='cpu', dtype=torch.float32),
                                 nn.Linear(self.width, 1, device='cpu', dtype=torch.float32))
            # Both arms initially predict no change. Shared gradients reach
            # the policy only after the projection learns nonzero weights.
            nn.init.zeros_(head[-1].weight)
            nn.init.zeros_(head[-1].bias)
        self.head = head.to(policy.device)
        self.optimizer = torch.optim.AdamW(self.head.parameters(), lr=RATE)
        self.totals = torch.zeros(6, dtype=torch.float64, device=policy.device)
        if state is not None:
            self._restore(state)

    def loss(self, features, labels):
        """Supervise chosen pre-action features. Future values are labels only."""
        import numpy as np
        import torch
        require(features.ndim == 2 and features.size(1) == self.width and features.is_floating_point()
                and isinstance(labels, np.ndarray) and labels.shape == (len(features),)
                and labels.dtype == np.float32, 'Expected one frozen delta per selected feature')
        mask = labels != MASK
        require(mask.any() and np.all(np.abs(labels[mask]) <= 2), 'Invalid or empty action-delta batch')
        if self.mode == 'detached':
            features = features.detach()
        prediction = self.head(features.float()).squeeze(1)
        y = torch.from_numpy(labels).to(prediction.device)
        valid = y != MASK
        error = (prediction-y).square().masked_fill(~valid, 0.).sum()
        n = valid.sum()
        with torch.no_grad():
            actual = y.masked_fill(~valid, 0.)
            self.totals += torch.stack([n, actual.sum(), actual.square().sum(),
                                        prediction.masked_fill(~valid, 0.).sum(), error.detach(),
                                        error.new_ones(())])
        return WEIGHT * error / n

    def report(self):
        n, total, squares, pred, error, batches = self.totals.tolist()
        require(all(math.isfinite(v) for v in (n, total, squares, pred, error, batches)),
                'Nonfinite action-delta report')
        return dict(mode=self.mode, horizon=HORIZON, weight=WEIGHT, choices=int(n), batches=int(batches),
                    target=total/n if n else None, prediction=pred/n if n else None,
                    zero_mse=squares/n if n else None, mse=error/n if n else None)

    def _config(self):
        return dict(version=1, mode=self.mode, width=self.width, horizon=HORIZON, weight=WEIGHT,
                    names=[name for name, _ in self.head.named_parameters()])

    def snapshot(self):
        # Copy even CPU tensors so a continued optimizer cannot mutate a snapshot.
        state = self.optimizer.state_dict()
        steps = int(next(iter(state['state'].values()))['step'].item()) if state['state'] else 0
        return deepcopy(dict(self._config(), head=self.head.state_dict(), optimizer=state, steps=steps))

    def _restore(self, state):
        import torch
        config = self._config()
        require(isinstance(state, dict) and state.keys() == {*config, 'head', 'optimizer', 'steps'}
                and all(state[k] == v for k, v in config.items()) and type(state['steps']) is int
                and state['steps'] >= 0, 'Incompatible action-delta checkpoint')
        saved, head = state['optimizer'], state['head']
        require(isinstance(saved, dict) and saved.keys() == {'state', 'param_groups'}
                and saved['param_groups'] == self.optimizer.state_dict()['param_groups']
                and isinstance(head, dict) and list(head) == config['names'],
                'Changed action-delta optimizer or parameter order')
        indices = saved['param_groups'][0]['params']
        require(isinstance(saved['state'], dict)
                and saved['state'].keys() == (set(indices) if state['steps'] else set()),
                'Incomplete action-delta optimizer')

        def matches(t, p):
            return (isinstance(t, torch.Tensor) and t.shape == p.shape and t.dtype == p.dtype
                    and torch.isfinite(t).all().item())

        for i, (name, param) in zip(indices, self.head.named_parameters(), strict=True):
            require(matches(head[name], param), 'Invalid action-delta parameters')
            if state['steps']:
                slot = saved['state'][i]
                require(isinstance(slot, dict) and slot.keys() == {'step', 'exp_avg', 'exp_avg_sq'}
                        and isinstance(slot['step'], torch.Tensor) and slot['step'].ndim == 0
                        and slot['step'].item() == state['steps'] and matches(slot['exp_avg'], param)
                        and matches(slot['exp_avg_sq'], param) and (slot['exp_avg_sq'] >= 0).all().item(),
                        'Invalid action-delta optimizer age or moments')
        self.head.load_state_dict(head)
        self.optimizer.load_state_dict(deepcopy(saved))
