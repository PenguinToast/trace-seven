"""E718. Alternate two independent PPO updates from a common policy.

Only combine weights inside one teacher-free lineage. Save the uncombined
steps so the exact policy, Adam history and mean can be reconstructed.
The half-step control keeps one serial optimizer and interpolates each step.
"""
from hashlib import sha256
from io import BytesIO
import json

import torch

from stream_fixture import require


MODES = ('merge', 'half')


def load(path, expected=None):
    raw = path.read_bytes()
    pin = sha256(raw).hexdigest()
    require(expected in (None, pin), 'Unexpected private checkpoint')
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True, 'Expected Scratch')
    return pin, state


def midpoint(left, right):
    require(list(left) == list(right) and left, 'Changed model layout')
    result = {}
    for name, a in left.items():
        b = right[name]
        require(a.shape == b.shape and a.dtype == b.dtype == torch.float32
                and a.device.type == b.device.type == 'cpu', 'Expected identical FP32 layouts')
        value = ((a.double() + b.double()) * .5).float()
        require(torch.isfinite(value).all(), 'Nonfinite pooled weights')
        result[name] = value
    return result


def tensors(rows):
    h = sha256()
    for key, value in rows:
        data = value.detach().cpu().contiguous()
        require(torch.isfinite(data).all(), 'Nonfinite weights or moments')
        h.update(json.dumps([key, str(data.dtype), list(data.shape)]).encode())
        h.update(data.numpy().tobytes())
    return h.hexdigest()


def signature(weights, optimizer):
    states = optimizer['state']
    require(states and all(set(v) == {'step', 'exp_avg', 'exp_avg_sq'} for v in states.values()),
            'Expected complete AdamW moments')
    return dict(model=tensors(weights.items()),
                moments=tensors(((index, k), states[index][k])
                                for index in sorted(states) for k in sorted(states[index])))


@torch.no_grad()
def install(model, optimizer, weights, previous):
    """Preserve all addresses used by captured forward, backward and fused AdamW."""
    current = optimizer.state_dict()
    require(previous['param_groups'] == current['param_groups']
            and previous['state'].keys() == current['state'].keys(), 'Changed private optimizer layout')
    copies = []
    for index, target in current['state'].items():
        src = previous['state'][index]
        require(src.keys() == target.keys(), 'Changed moment keys')
        for name, value in target.items():
            origin = src[name]
            require(origin.shape == value.shape and origin.dtype == value.dtype, 'Changed moment shape')
            copies.append((value, origin))
    model.load_state_dict(weights)
    for target, value in copies:
        target.copy_(value)
    actual = signature(model.state_dict(), optimizer.state_dict())
    require(actual == signature(weights, previous), 'Failed to restore the projected step')
    return actual


class Pair:
    """One stream per parity for merge, a single sequential stream for half."""
    def __init__(self, mode, pin, parent):
        require(mode in MODES, 'Unknown update mode')
        self.mode = mode
        self.weights = parent['model']
        self.optimizers = [(pin, parent['optimizer'])] * (2 if mode == 'merge' else 1)
        self.pending = None
        self.index = 0

    def accept(self, pin, state):
        require(state['step'] == 2*(self.index+1), 'Out-of-order private step')
        side = self.index % len(self.optimizers)
        self.optimizers[side] = pin, state['optimizer']
        if self.mode == 'half':
            self.weights = midpoint(self.weights, state['model'])
        elif side == 0:
            self.pending = state['model']
        else:
            self.weights = midpoint(self.pending, state['model'])
            self.pending = None
        self.index += 1

    def next_step(self):
        pin, optimizer = self.optimizers[self.index % len(self.optimizers)]
        return self.weights, optimizer, dict(mode=self.mode, index=self.index, optimizer=pin)


class Trial:
    def __init__(self, mode, path, parent_pin, opening_pin):
        self.path, self.opening = path, opening_pin
        self.pair = Pair(mode, *load(path, parent_pin))
        self.previous = opening_pin

    def begin(self, model, opt, boundary, args):
        require(boundary.start == 1 and args.resume_sha256 == self.opening and args.epochs == 2
                and args.carry_adam and args.shared_encoder and args.iterations % 2 == 0
                and boundary.initial == self.pair.optimizers[0][0], 'Unexpected pooling start')
        # The raw updates are evidence, never a serial PPO restart point.
        boundary.config = dict(boundary.config, pool=self.pair.mode)
        self.pair.accept(*load(args.resume, self.opening))

    def prepare(self, model, opt, index):
        weights, adam, proof = self.pair.next_step()
        require(index == proof['index'], 'Skipped update')
        proof.update(previous=self.previous, **install(model, opt, weights, adam))
        return proof

    def saved(self, path):
        pin, state = load(path)
        self.pair.accept(pin, state)
        self.previous = pin
