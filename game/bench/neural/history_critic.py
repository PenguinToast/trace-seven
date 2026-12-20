"""E737. A separate CPU critic fitted only after scoring a complete audited rollout.

Each row contains the acting seat's pre-action state, GRU input and forecast,
then the same data at the opponent's last strictly earlier observation, with
presence and age. No hidden history or fitted weights enter the playing net.
"""
from copy import deepcopy

import numpy as np
import torch
from torch.nn import functional as F


SEAT = 48 + 192 + 1
WIDTH = 2 * SEAT + 2
HIDDEN = 64
BATCH = 4096
RECIPE = dict(version=1, seed=737, width=WIDTH, hidden=HIDDEN, batch=BATCH, lr=.0003)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def _tensor(value, shape, dtype=torch.float32):
    return (type(value) is torch.Tensor and value.layout == torch.strided and value.device.type == 'cpu'
            and value.shape == shape and value.dtype == dtype and torch.isfinite(value).all().item())


def _metrics(values, forecast, blended, results):
    # Half a signed expectation plus .5 is the probability of winning.
    def brier(v):
        return float(np.mean((v - results)**2, dtype=np.float64) / 4) if n else 0.
    n = len(values)
    delta = blended - values
    return dict(rows=n, changed=int(np.count_nonzero(delta)), base_brier=brier(values),
                critic_brier=brier(forecast), blended_brier=brier(blended),
                delta_rms=float(np.mean(delta**2, dtype=np.float64)**.5) if n else 0.)


class Critic:
    def __init__(self, mode):
        require(mode in ('own', 'joint'), 'Unknown history critic mode')
        self.mode = mode
        self.updates = self.adam_steps = 0
        self._rng = torch.Generator(device='cpu').manual_seed(RECIPE['seed'])
        # nn.Linear's default initializer consumes the global policy RNG.
        def parameter(*shape):
            return torch.nn.Parameter(torch.zeros(shape, device='cpu', dtype=torch.float32))
        self._params = dict(first=parameter(HIDDEN, WIDTH), bias=parameter(HIDDEN),
                            last=parameter(1, HIDDEN), intercept=parameter(1))
        with torch.no_grad():
            self._params['first'].uniform_(-WIDTH**-.5, WIDTH**-.5, generator=self._rng)
        self._optimizer = torch.optim.AdamW(self._params.values(), lr=RECIPE['lr'], foreach=False)

    def _residual(self, x):
        # x is a private minibatch. Keep transforms local to a row so even
        # scaling cannot depend on later observations of the same game.
        if self.mode == 'own':
            x[:, SEAT:].zero_()
        else:
            x[:, SEAT:-2].mul_(x[:, -2:-1])
            x[:, SEAT:SEAT+48].asinh_()
            x[:, -1].asinh_()
        x[:, :48].asinh_()
        p = self._params
        hidden = F.linear(x, p['first'], p['bias']).tanh()
        return F.linear(hidden, p['last'], p['intercept']).flatten()

    @torch.enable_grad()
    def step(self, features, values, results):
        """Freeze all predictions before one shuffled pass over signed outcomes."""
        require(all(isinstance(a, np.ndarray) and a.dtype == np.float32 for a in (features, values, results))
                and values.ndim == 1 and len(values) and features.shape == (len(values), WIDTH)
                and results.shape == values.shape, 'Expected complete float32 history arrays')
        require(np.all((features[:, 0] == 0) | (features[:, 0] == 1))
                and np.array_equal(features[:, SEAT-1], values) and np.all(np.abs(values) <= 1)
                and np.all(np.abs(results) == 1), 'Invalid seat, forecast or terminal outcome')
        if self.mode == 'joint':
            present = features[:, -2]
            require(np.all((present == 0) | (present == 1)) and np.all(np.abs(features[:, -3]) <= 1)
                    and np.all(features[:, -1] >= 0), 'Invalid opposing history')
        width = WIDTH if self.mode == 'joint' else SEAT
        # Avoid a second full copy of a 170k-row rollout. Only the current
        # minibatch is copied for the in-place transforms above.
        x = torch.from_numpy(np.ascontiguousarray(features))
        forecast = values.copy()
        with torch.no_grad():
            for start in range(0, len(values), BATCH):
                block = slice(start, start+BATCH)
                require(np.isfinite(features[block, :width]).all(), 'Nonfinite critic input')
                if self.updates:
                    forecast[block] += self._residual(x[block].clone()).numpy()
        require(np.isfinite(forecast).all(), 'Nonfinite history critic forecast')
        np.clip(forecast, -1., 1., out=forecast)
        blended = (values + forecast) * .5 if self.updates else values.copy()
        target = torch.from_numpy(results - values)
        batches = 0
        for ids in torch.randperm(len(values), generator=self._rng, device='cpu').split(BATCH):
            self._optimizer.zero_grad(set_to_none=True)
            prediction = self._residual(x.index_select(0, ids))
            loss = F.mse_loss(prediction, target.index_select(0, ids))
            loss.backward()
            self._optimizer.step()
            batches += 1
        self._optimizer.zero_grad(set_to_none=True)
        require(all(torch.isfinite(p).all() for p in self._params.values()), 'Nonfinite critic fit')
        self.updates += 1
        self.adam_steps += batches
        receipt = dict(mode=self.mode, updates=self.updates, rows=len(values),
                       batches=batches, adam_steps=self.adam_steps)
        for side, name in enumerate(('corp', 'runner')):
            mask = features[:, 0] == side
            receipt[name] = _metrics(values[mask], forecast[mask], blended[mask], results[mask])
        return blended, receipt

    def state_dict(self):
        """A weights_only-compatible snapshot independent of later optimizer steps."""
        return dict(recipe=RECIPE.copy(), mode=self.mode, updates=self.updates, adam_steps=self.adam_steps,
                    rng=self._rng.get_state(), optimizer=deepcopy(self._optimizer.state_dict()),
                    weights={k: p.detach().clone() for k, p in self._params.items()})

    def load_state_dict(self, state):
        """Validate mode, shapes, private generator and AdamW slots before replacing anything."""
        require(type(state) is dict and set(state) == {'recipe', 'mode', 'updates', 'adam_steps',
                'rng', 'optimizer', 'weights'} and state['recipe'] == RECIPE and state['mode'] == self.mode,
                'Changed history critic recipe')
        updates, steps = state['updates'], state['adam_steps']
        require(type(updates) is int and type(steps) is int and 0 <= updates <= steps
                and bool(updates) == bool(steps), 'Invalid history critic counters')
        weights = state['weights']
        require(type(weights) is dict and weights.keys() == self._params.keys()
                and all(_tensor(weights[k], p.shape) for k, p in self._params.items()),
                'Invalid history critic parameters')
        opt = state['optimizer']
        expected = self._optimizer.state_dict()['param_groups']
        require(type(opt) is dict and set(opt) == {'state', 'param_groups'} and opt['param_groups'] == expected
                and type(opt['state']) is dict and set(opt['state']) == (set(expected[0]['params']) if steps else set()),
                'Changed history critic optimizer')
        for i, slot in opt['state'].items():
            shape = list(self._params.values())[i].shape
            require(type(slot) is dict and set(slot) == {'step', 'exp_avg', 'exp_avg_sq'}
                    and _tensor(slot['step'], ()) and slot['step'].item() == steps
                    and _tensor(slot['exp_avg'], shape) and _tensor(slot['exp_avg_sq'], shape)
                    and (slot['exp_avg_sq'] >= 0).all(), 'Invalid history critic AdamW moments')
        rng = torch.Generator(device='cpu')
        require(_tensor(state['rng'], rng.get_state().shape, torch.uint8), 'Invalid history critic generator')
        rng.set_state(state['rng'])
        self._optimizer.load_state_dict(deepcopy(opt))
        with torch.no_grad():
            for k, p in self._params.items():
                p.copy_(weights[k])
        self._rng = rng
        self.updates, self.adam_steps = updates, steps
