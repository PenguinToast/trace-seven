"""E910. Isolated compact PPO test of E908's two-block predictor.

No change to the E907 launch, model.forward, policy logits or rollout.
Exercise the policy mean and the centered sampled option in a private
training-only module. Never backpropagate through the weighting policy.
"""
from functools import partial
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import future_menu
import future_overlay
from future_objective import require


def representation(readout, choice, logits, legal, *, split):
    # A padding row may have no legal move. Mask again after normalizing
    # so that its mean is zero and it has no influence on other rows.
    fixed = logits.detach().float().masked_fill(~legal, -torch.inf)
    probs = fixed.softmax(-1).masked_fill(~legal, 0)
    with torch.autocast(device_type=readout.device.type, enabled=False):
        mean = torch.bmm(probs.unsqueeze(1), readout.float()).squeeze(1)
    extra = choice.float()-mean if split else torch.zeros_like(mean)
    return torch.cat((mean, extra), dim=1)


def render(name, source, *, split):
    raw = future_overlay.render(name, source)
    if name != 'encoder_pack.py':
        return raw
    original = b'net.effects(choice).float(), choice'
    require(type(split) is bool and raw.count(original) == 1, 'Changed E899 readout')
    raw = raw.replace(
        original, b'net.effects(choice).float(), representation(readout, choice, logits, legal, split='
        + str(split).encode() + b')')
    raw += b'\nfrom future_residual import representation\n'
    compile(raw, name, 'exec')
    return raw


def exercise():
    import future_smoke as smoke
    require(not torch.cuda.is_available(), 'Hide CUDA for this fixture')
    torch.set_num_threads(1)
    raw = (smoke.ROOT/'weights'/(smoke.PARENT+'.pt')).read_bytes()
    require(sha256(raw).hexdigest() == smoke.PARENT, 'Unexpected parent')
    initial = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    require(initial['metadata']['teacher_free'] is True and initial['optimizer'], 'Wrong history')
    layout, results, audit = smoke.batch()
    control = smoke.run(layout, None, initial)
    future_menu.stage(layout.cache, results)
    learners, heads = [], {}
    for split in (False, True):
        use = partial(render, split=split)
        for mode in ('probe', 'shared'):
            run = smoke.run(layout, mode, initial, render=use, blocks=2)
            same = mode == 'probe'
            for key in ('model', 'optimizer'):
                require((run[key] == control[key]) is same, 'Unexpected effect on PPO')
            if not same:
                learners.append(run['model'])
            for baseline, row in zip(control['passes'], run['passes'], strict=True):
                if same:
                    require(baseline == {k: v for k, v in row.items() if k != 'forecast'}, 'Changed probe log')
                require(row['forecast']['eligible'] > 0, 'Missing forecast labels')
            heads[('split' if split else 'mean')+'-'+mode] = [p['forecast'] for p in run['passes']]
    require(len(set(learners)) == 2, 'The second block had no effect')
    for i in range(2):
        require(len({(v[i]['steps'], v[i]['eligible']) for v in heads.values()}) == 1, 'Unequal budgets')
    return dict(rows=audit['rows'], heads=heads, distinct_shared_parameters=True, detached_matches=True)


if __name__ == '__main__':
    print(json.dumps(exercise(), allow_nan=False))
