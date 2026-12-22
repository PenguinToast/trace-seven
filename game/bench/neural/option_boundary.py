"""E1311. Locate the non-Runner divergence in the recorded grouped comparison.

Run option_boundary.py on a CPU in operator game/. No new games are
accepted. Replay the two complete original batch shapes only up to the
first divergence on deal 24. A prefix alone cannot authorize training.
"""
import json
from pathlib import Path
from random import Random
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import option_field as field
from option_field import pilot


PINS = {'hold': '5efc0e5ffade95ed3776cca8606208193280e51f88310fa2e6725fe0e9260311',
        'grouped': '8b7eedf202a71c2e89e4e5b72f19e32acb320b713b248b6e0b541cc044f03e66'}
DEAL, OFFSET = 24, 48


class PrefixComplete(Exception):
    """Close the shadow process before it can publish a full trajectory."""


@torch.no_grad()
def capture(root, arm, net):
    directory = field.directory(root, arm)
    report = json.loads(pilot.checked(directory/'report.json', PINS[arm]))
    path = directory/'work-0.json'
    spec = json.loads(pilot.checked(path, report['files'][path.name]))
    choices = json.loads(pilot.checked(directory/'accepted-0.json', report['files']['accepted-0.json']))['trace']
    seed, n = spec['seed'], spec['games']
    sim = pilot.Manual(path, pilot.source.EXE, shadow=True)
    config = dict(version=2, parallel=n, maxSteps=pilot.POLICY_LIMIT, seed=seed)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    forward = pilot.Forward(net, None, n, optimized=True)
    rng = Random(f'{seed}/move/{DEAL}/corp')
    shapes, rows = [], []
    try:
        with sim([], config, jobs, None) as driver:
            for step in range(OFFSET+1):
                items = driver.receive(0)['batch']
                scores, _, hidden, _ = forward.step(items, bf16=False)
                answers = [choices[i][len(driver.trace[i])] for i, _ in driver.pending]
                j, = [k for k, (i, _) in enumerate(driver.pending) if i == DEAL]
                width = driver.pending[j][1]
                require(len(driver.trace[DEAL]) == step and items[j]['i'] == DEAL, 'Different trace index')
                shapes.append(forward.shape)
                rows.append(bytes(items[j]['row']))
                if width > 1 and items[j]['side'] == 'corp':
                    u = rng.random()
                    if step == OFFSET:
                        logp = scores.log_softmax(1)[j, :width].numpy()
                        mass = np.exp(logp.astype(float))
                        cdf = mass.cumsum()/mass.sum()
                        require(width == 2 and int(u >= cdf[0]) == answers[j], 'Different sampling result')
                        evidence = dict(draw=u, threshold=float(cdf[0]), selected=answers[j], shape=forward.shape)
                        raise PrefixComplete
                driver.send(0, answers)
    except PrefixComplete:
        return spec, choices[DEAL][:OFFSET], rows, shapes, hidden[j].clone(), logp, evidence
    raise ValueError('Missing Corp decision')


def run():
    root = field.cpu()
    net = list(pilot.policies(root, field.SLOT))[-1]
    a, b = (capture(root, arm, net) for arm in PINS)
    require(a[:3] == b[:3] and a[6]['draw'] == b[6]['draw'] and a[6]['selected'] != b[6]['selected'],
            'Unmatched history or sampled action')
    return dict(hold=a[6], grouped=b[6], shapes=sum(x != y for x, y in zip(a[3], b[3], strict=True)),
                hidden=float((a[4]-b[4]).abs().max()), logp=float(abs(a[5]-b[5]).max()))


if __name__ == '__main__':
    print(json.dumps(run(), allow_nan=False))
