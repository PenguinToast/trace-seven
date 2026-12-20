"""E750. Estimate persistent exploration on existing E744 menus, without simulation.

From game/ run exposure_readback.py control|offer|common on CPU. Report
the unadjusted policy at both temperatures and the sampling distribution
during training. No choice, hidden target, win or future row enters a score.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
import offer_trial
import plasticity
from play_prior import PlayPrior, _training
from stream_fixture import require


def masks(state, actions, low):
    """Sum mass over targets and copies, never count a menu more than once."""
    main = (state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2) & (state[:, 24] == 0)
    ids, kinds = actions[:, :, 0].long(), actions[:, :, 1]
    active = main & ((kinds != 0).sum(1) > 1)
    play = (kinds == 4) & active[:, None]
    return dict(play=play, low=play & low[ids])


def aggregate(mass, available):
    """Give each history with an opportunity the same weight."""
    size = 2*plasticity.data.STEPS
    count = available.reshape(-1, size).sum(1)
    use = count > 0
    require(bool(use.any()) and (mass[~available] == 0).all(), 'Missing or incompatible menus')
    means = mass.reshape(-1, size).sum(1)[use]/count[use]
    return dict(menus=int(count.sum()), games=int(use.sum()), probability=float(means.mean()))


@torch.inference_mode()
def score(net, groups, low, prior):
    rows = []
    for batch in groups:
        logits = plasticity.outputs(net, batch)[0].masked_fill(~batch.legal, -torch.inf)
        state, _, actions = batch.inputs
        training = prior(state, actions, logits) if prior else logits
        scores = dict(ordinary=logits, evaluation=logits/.6, sampling=training)
        entry = {}
        for field, mask in masks(state, actions, low).items():
            entry[field] = dict(available=mask.any(1),
                                **{key: (z.double().softmax(1)*mask).sum(1) for key, z in scores.items()})
        rows.append(entry)
    result = {}
    for field in rows[0]:
        parts = {k: torch.cat([row[field][k] for row in rows]) for k in rows[0][field]}
        available = parts.pop('available')
        result[field] = {k: aggregate(v, available) for k, v in parts.items()}
    return result


def report(mode):
    torch.set_num_threads(1)
    folder = offer_trial.folder(mode)
    receipt = json.loads((folder/'trained.json').read_bytes())
    require(receipt['games'] == 20736, 'Incomplete E734 training')
    ids, runner, offered, selected = _training()
    low = torch.from_numpy(runner & (offered >= 100) & (selected < 10))
    results = {}
    for arm in 'ab':
        learner = receipt['learners'][arm]
        raw = (folder/'graph'/(arm+'-graph')/'0023.pt').read_bytes()
        pin = sha256(raw).hexdigest()
        require(len(learner['checkpoints']) == 24 and pin == learner['checkpoints'][-1],
                'Wrong E734 endpoint')
        spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
        net, state = model.load(BytesIO(raw), spec, 'cpu')
        meta = state['metadata']
        prior = None if mode == 'control' else PlayPrior(spec, mode, 'cpu')
        require(meta['teacher_free'] and net.config == plasticity.CONFIG and tuple(spec['cardIds']) == ids
                and meta.get('play_prior') == (mode if prior else None)
                and meta.get('prior_sha256') == (prior.digest() if prior else None), 'Changed training adjustment')
        results[arm] = dict(checkpoint=pin, plays=learner['plays'],
                            **score(net.eval(), plasticity.batches(spec), low, prior))
    return dict(mode=mode, inputs=plasticity.OPENINGS, **results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=('control', *offer_trial.MODES))
    print(json.dumps(report(parser.parse_args().mode), allow_nan=False))
