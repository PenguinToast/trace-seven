"""E1108. Keep only the incoming-message projection at the original row count.

Run actor_receive.py IN.npz CHECKPOINT --repeats 6 beside the E1094
probe and its frozen dependencies. No sampler, model or rollout changes.
"""
import argparse
import json
from pathlib import Path
import sys
from unittest.mock import patch

import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_drift as drift
from actor_drift import graph, require


def projection(linear, x, batch, slots):
    """Retain compact indices. Give one linear layer the dense GEMM dimensions."""
    require(x.ndim == 3 and x.size(0) == 1 and 0 < x.size(1) <= batch*slots,
            'Expected one packed board within the original capacity')
    count = x.size(1)
    padded = F.pad(x, (0, 0, 0, batch*slots-count)).view(batch, slots, -1)
    return linear(padded).flatten(0, 1)[:count].unsqueeze(0)


def incoming(forward):
    def call(net, inputs, layout=None):
        if layout is None:
            return forward(net, inputs)
        batch, slots = inputs[1].shape[:2]
        linear = net.receive.forward
        calls = []

        def apply(x):
            calls.append(x.size(1))
            return projection(linear, x, batch, slots)

        with patch.object(net.receive, 'forward', apply):
            out = forward(net, inputs, layout)
        require(calls == [layout[0].size(1)], 'Unexpected incoming message projection')
        return out
    return call


def report(path, checkpoint, repeats):
    require(graph.digest(Path(graph.__file__)) == drift.BENCH and
            graph.digest(Path(graph.model.__file__)) == drift.MODEL, 'Unexpected frozen sources')
    with patch.object(graph, 'forward', incoming(graph.forward)):
        data = graph.bench(path, drift.FRAMES, checkpoint, repeats)
    require(tuple(data['frames']) == graph.FRAMES, 'Missing graph buckets')
    for entry in data['frames'].values():
        checks = entry['checks']
        require(len(checks) == 2, 'Missing memory state')
        entry['exact'] = all(not any(c['max_abs']) and c['belief_max_abs'] == c['changed_top'] == 0
                             for c in checks)
    data['exact'] = all(e['exact'] for e in data['frames'].values())
    return data


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    cli.add_argument('checkpoint', type=Path)
    cli.add_argument('--repeats', type=int, default=6)
    print(json.dumps(report(**vars(cli.parse_args())), allow_nan=False))
