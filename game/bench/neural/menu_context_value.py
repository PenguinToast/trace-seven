"""E1330. Give an action forecast direct state and linked piece evidence.

Recreate menu_context_capture.py first. Evaluate the E1329 distribution
loss with frozen decision features, then visible state, then the menu.
No outcome or proposed move index enters the features.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_context_capture as capture
import outcome_atoms as atoms
from checkpoint_window import regular, require

panel = atoms.panel
PIN = 'daa49ffac3eecab55fcde7eef089c0a4c7396a12f412fcd7d5aedd26618c76a7'
STATE = len(capture.STATES)
ACTION = len(capture.ACTIONS)
WIDTH = STATE+ACTION+38


def scaled(x):
    return x.sign()*x.abs().log1p()


class Context(atoms.Forecast):
    """All new paths start at zero. Identical parameters across ablations."""
    def __init__(self, width, counts):
        require(width == 192+WIDTH, 'Changed action readout')
        super().__init__(192, counts)
        self.board = nn.Parameter(torch.zeros(STATE, 32))
        self.kind = nn.Parameter(torch.zeros(128, 32))
        self.details = nn.Parameter(torch.zeros(ACTION-1, 32))
        self.zones = nn.Parameter(torch.zeros(2, 32, 32))
        self.cards = nn.Parameter(torch.zeros(2, 18, 32))

    def hidden(self, features, mean):
        z, state, action, source, target = features.split([192, STATE, ACTION, 19, 19], -1)
        current = mean[..., :192]
        h = self.option(z-current) + self.context(current)
        h = h + scaled(state) @ self.board
        kind = action[..., 0].long()
        h = h + self.kind[kind]*(kind > 0).unsqueeze(-1) + scaled(action[..., 1:]) @ self.details
        for j, piece in enumerate((source, target)):
            zone = piece[..., 0].long()
            effect = self.zones[j, zone] + scaled(piece[..., 1:]) @ self.cards[j]
            h = h + effect*(zone > 0).unsqueeze(-1)
        return h.tanh()

    def forward(self, features, mean):
        return self.output(self.hidden(features, mean))


def inputs(folder, data, entries, n_query, *, include_fit=False):
    raw = regular(folder/capture.FILE).read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Different observation history')
    with np.load(BytesIO(raw), allow_pickle=False) as pack:
        state, actions, rows = (pack[k] for k in ('state', 'actions', 'roots'))
    n = data['n']
    require(state.shape == (len(n), STATE) and actions.shape == (n.sum(), WIDTH-STATE)
            and np.array_equal(state[:, 0], data['turn'])
            and np.all((actions[:, 0] > 0) & (actions[:, 0] < 128))
            and np.all((actions[:, [ACTION, ACTION+19]] >= 0) & (actions[:, [ACTION, ACTION+19]] < 32)),
            'Changed state, kind or link')
    ids = data['game'][rows]
    keep = np.ones(len(rows), bool) if include_fit else data['match'][rows] % 3 == 0
    require([(int(i//430), int(i%430)) for i in ids[keep]] == entries
            and np.array_equal(n[rows[keep]], n_query), 'Wrong counterfactual menus')
    x = torch.zeros(len(n), int(n.max()), WIDTH, dtype=torch.int16)
    x[:, :, :STATE] = torch.from_numpy(state)[:, None]
    legal = torch.arange(int(n.max())) < torch.from_numpy(n[:, None])
    x[:, :, STATE:][legal] = torch.from_numpy(actions)
    return x, torch.from_numpy(rows[keep])


def prepare(folder):
    study = atoms.prepare(folder)
    # A legal move can have zero reconstructed mass. Use actual menu widths.
    widths = []
    for learner in range(4):
        _, _, roots = panel.paired.visible.source(folder, learner)
        widths.extend(len(r['scores']) for i, r in enumerate(roots) if i % 3 == 0 and r)
    context, lookup = inputs(folder, study.data, study.entries, np.asarray(widths))
    study.z = torch.cat([study.z, context], dim=-1)
    study.query = torch.cat([study.query, context[lookup, :study.query.size(1)]], dim=-1)
    return study


def report(folder):
    study = prepare(folder)
    forecasts, info = {}, {}
    # In-place ablation after each fit avoids enlarging the replay buffer.
    for group, offset in (('full', None), ('state', 192+STATE), ('readout', 192)):
        if offset is not None:
            study.z[..., offset:] = 0
            study.query[..., offset:] = 0
        chosen, mean = study.selected()
        for key in ('one', 'two'):
            labels = torch.from_numpy(study.targets[key]).float()
            _, net = atoms.train(chosen, mean, labels, study.fit, factory=Context)
            info[group, key] = atoms.conditional(net, study.z, study.p, study.check, study.logged,
                                                 labels, study.data['match'])
            forecasts[group, key] = study.preference(net)
    result = {}
    for j, key in enumerate(('one', 'two')):
        full = forecasts['full', key]
        result[key] = dict(log_gain={g: info[g, key] for g in ('readout', 'state', 'full')},
                           full_vs_readout=study.compare(j, forecasts['readout', key], full),
                           full_vs_state=study.compare(j, forecasts['state', key], full))
    return result


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), allow_nan=False, sort_keys=True))
