"""E1119. Merge the two Scratch rates within a lineage before a single forward pass.

Use the pinned E1100 CPU environment, CUDA hidden, from operator game/.
--stage creates the four inference-only checkpoints. --play reuses isolated
control copies. No arguments reconstructs and checks the model and panel evidence
even after the four disposable .pt files have been retired.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, digest
import circuit_growth
import circuit_panels as cp
from choice_temperature import timings
from curve import matched_panels
from dual_report import require
import sweep_rule

ROOT = Path('.neural/rms-e1119')
START = '5223fad4f60238f0315bab6c99abc2389c11c227caa4e9a2c2130c6655186910'
MODES = ('mean', 'rms')


def diagonal(state, steps, eps, shape):
    require(set(state) == {'step', 'exp_avg', 'exp_avg_sq'} and state['step'].item() == steps,
            'Changed AdamW history')
    variance = state['exp_avg_sq']
    require(variance.dtype == torch.float32 and variance.shape == shape and torch.isfinite(variance).all()
            and (variance >= 0).all(), 'Invalid second moment')
    # At the pinned ages 1 - .999**steps rounds to exactly one in FP64.
    require(1 - .999**steps == 1., 'Unexpectedly young optimizer')
    return variance.double().sqrt()+eps


def mix(left, right, a, b):
    require(left.shape == right.shape == a.shape == b.shape and left.dtype == right.dtype == torch.float32
            and torch.isfinite(left).all() and torch.isfinite(right).all() and (a > 0).all() and (b > 0).all(),
            'Invalid mixture')
    x, y = left.double(), right.double()
    mean = (x+y)*.5
    weighted = mean+(x-y)*.5*((a-b)/(a+b))
    require(torch.isfinite(weighted).all(), 'Invalid merge')
    return mean.float(), weighted.float()


def check(state, parent):
    meta, opt = state['metadata'], state['optimizer']
    warm = meta['warm_rate']
    group, = opt['param_groups']
    require(meta['teacher_free'] is True and meta['profile'] == sweep_rule.PROFILE and state['step'] == 480
            and warm['seed'] == parent['seed'] and warm['workload'] == parent['workload']
            and warm['parent']['checkpoint'] == parent['initial']
            and warm['rate'] == group['lr'] == parent['rate'] and group['eps'] == 1e-8
            and group['betas'] == (.9, .999) and not group['amsgrad']
            and group['params'] == list(range(104)) and len(state['model']) == 104,
            'Wrong Scratch endpoint')
    expected = {i for i, key in enumerate(state['model']) if not key.startswith('belief.')}
    require(len(expected) == 100 and opt['state'].keys() == expected, 'Unexpected optimized tensors')


def merge(pair, parents):
    left, right = pair
    for state, parent in zip(pair, parents, strict=True):
        check(state, parent)
    keys = ('config', 'schema', 'catalog_hash')
    require(all(left[k] == right[k] for k in keys) and list(left['model']) == list(right['model']),
            'Different networks')
    models = {mode: {k: left[k] for k in keys} | dict(step=0, model={}, metadata=dict(
        teacher_free=True, profile=sweep_rule.PROFILE, inference_only=True, experiment='E1119',
        method=mode, origins=[p['checkpoint'] for p in parents])) for mode in MODES}
    change = separation = weight = 0.
    count = 0
    for idx, name in enumerate(left['model']):
        x, y = left['model'][name], right['model'][name]
        if name.startswith('belief.'):
            # This head has no optimizer history. Both arms take the same midpoint.
            points = [((x.double()+y.double())*.5).float()]*2
        else:
            a, b = [diagonal(s['optimizer']['state'][idx], p['adam_steps'], 1e-8, x.shape)
                    for s, p in zip(pair, parents, strict=True)]
            points = mix(x, y, a, b)
            weight += (a/(a+b)).sum().item()
            count += x.numel()
            change += (points[0].double()-points[1]).square().sum().item()
            separation += (x.double()-y).square().sum().item()
        for model, point in zip(models.values(), points, strict=True):
            model['model'][name] = point
    require(0 < change < .25*separation, 'Expected a distinct internal point')
    return models, dict(parameters=count, left_weight=weight/count, relative_shift=(change/separation)**.5)


def checkpoint_bytes(state):
    stream = BytesIO()
    torch.save(state, stream)
    return stream.getvalue()


def inputs(field, name, reference, start, origins):
    points, pair, parents = {}, [], []
    for lane in field.rule.LANES:
        parent = origins[name][lane]
        sha = parent['checkpoint']
        require(sha == start['panels'][name][lane+'-0']['sha'], 'Changed play parent')
        path = regular(field.root/'weights'/(sha+'.pt'))
        data = path.read_bytes()
        require(sha256(data).hexdigest() == sha, 'Changed model')
        pair.append(torch.load(BytesIO(data), weights_only=True, map_location='cpu'))
        parents.append(parent)
        points[name, lane, 0] = path, sha
    controls, rows = cp.grid(name, points, reference, False, field)
    require(controls == start['controls'][name], 'Changed reference games')
    models, info = merge(pair, parents)
    return controls, rows, models, info


def run(stage, play):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(),
            'Expected CPU execution')
    field = cp.study(sweep=True)
    reference = field.reference()
    baseline = regular(field.root/'through-0.json').read_bytes()
    require(sha256(baseline).hexdigest() == START, 'Changed parent evaluation')
    start = json.loads(baseline)
    raw = regular(field.plan.TARGET/'origins.json').read_bytes()
    require(sha256(raw).hexdigest() == sweep_rule.PARENTS, 'Changed parent manifest')
    origins = field.plan.parents.decode(raw, sweep_rule.PARENTS)
    require(ROOT.resolve() == ROOT.absolute(), 'Unexpected field path')
    plans, solo = {}, {}
    for i, name in enumerate(field.rule.SEEDS):
        folder = ROOT/name
        require(folder.resolve() == folder.absolute(), 'Unexpected folder')
        if stage:
            folder.mkdir(parents=True)
            (folder/'controls/dev').mkdir(parents=True)
        controls, solo[name], models, info = inputs(field, name, reference, start, origins)
        cache = folder/'controls/dev'
        keys = {p.name for p in (field.root/name/'controls/dev').glob('*.json')}
        require(len(keys) == 4 and {json.loads(regular(field.root/name/'controls/dev'/p).read_bytes())['checksum']
                                    for p in keys} == set(controls.values()), 'Wrong cached controls')
        for path in sorted(keys):
            raw = regular(field.root/name/'controls/dev'/path).read_bytes()
            if stage:
                with (cache/path).open('xb') as f:
                    f.write(raw)
            require(regular(cache/path).read_bytes() == raw, 'Changed isolated control')
        require({p.name for p in cache.iterdir()} == keys, 'Unexpected controls')
        hashes = {}
        for mode, model in models.items():
            raw = checkpoint_bytes(model)
            path = folder/(mode+'.pt')
            if stage:
                with path.open('xb') as f:
                    f.write(raw)
            hashes[mode] = sha256(raw).hexdigest()
            # Verification regenerates every byte from pinned parents. A retired
            # copy is optional only when its hash can be checked against the
            # original plan and the complete scorecard below.
            if stage or play or os.path.lexists(path):
                require(digest(regular(path)) == hashes[mode], 'Changed candidate')
        plans[name] = dict(controls=controls, hashes=hashes, order=MODES[::1-2*i], **info)
    growth = circuit_growth.report(solo, [0], rule=field.rule)
    require(json.loads(json.dumps(growth, allow_nan=False)) == start['growth'], 'Changed parent scores')
    document = json.dumps(plans, sort_keys=True, allow_nan=False).encode()
    if stage:
        with (ROOT/'plan.json').open('xb') as f:
            f.write(document)
    require(regular(ROOT/'plan.json').read_bytes() == document, 'Changed comparison')
    if stage:
        return plans

    def grid(name):
        folder, plan = ROOT/name, plans[name]
        results = {}
        for mode in plan['order']:
            path, output = folder/(mode+'.pt'), folder/mode
            if play:
                cp.play(output, name, path, folder/'controls', field)
                require(digest(regular(path)) == plan['hashes'][mode], 'Model changed during play')
            for lane in field.rule.LANES:
                change, spec, _, _, _ = matched_panels(output, field.root/name/(lane+'-0'))
                require(change == 'checkpoint' and spec['checkpoint'] == plan['hashes'][mode]
                        and spec['controls'] == plan['controls'] and spec['reference'] == reference
                        and json.loads(regular(output/'report.json').read_bytes())['settings'] == spec,
                        'Wrong evaluation')
            results[mode] = timings(output, True, plan['controls'])
            print(name, mode, results[mode], file=sys.stderr, flush=True)
        return results

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = dict(zip(plans, pool.map(grid, plans), strict=True))
    require(field.reference() == reference, 'Changed evaluator')
    return results


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    action = cli.add_mutually_exclusive_group()
    action.add_argument('--stage', action='store_true')
    action.add_argument('--play', action='store_true')
    print(json.dumps(run(**vars(cli.parse_args())), allow_nan=False))
