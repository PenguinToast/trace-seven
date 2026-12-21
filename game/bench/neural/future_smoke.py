"""E902. Offline two-pass integration check of the E899 delta on CPU.

Use the operator game directory with the CPU training Python. Reconstruct
the E846 input once, validate the labels against the entire batch and
exercise the frozen PPO path on the same games in all arms. Behavior
scores and input memories are synthetic. Never save these test policies.
"""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from types import ModuleType, SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import descriptor_stage as recorded
import future_menu
from future_objective import Forecast, require
import future_overlay

ROOT = Path('.neural/relay-field-e859')
SOURCE = ROOT/'.neural/bounded-ab-source/bench/neural'
PARENT = '0d5143abcb66cae006811be2fb07ee753fe60945220d92aa80038fc2f245a14d'
ENCODER = 'dfa4fae8c40b55e9763434f2160f041de6912a9d51c4737e49d09deb499122d5'


def modules(treatment, *, render=future_overlay.render):
    """Compile only reviewed code, never arbitrary archive members."""
    loaded = {}
    for name in ('learning', 'encoder_pack', 'ppo_graph', 'encoder_graph'):
        path = SOURCE/(name+'.py')
        module = ModuleType(name)
        module.__file__ = __file__
        data = path.read_bytes()
        pin = ENCODER if name == 'encoder_graph' else future_overlay.ORIGINAL[path.name]
        require(sha256(data).hexdigest() == pin, 'Changed E859 module')
        if treatment and name != 'encoder_graph':
            data = render(path.name, data)
        with patch.dict(sys.modules, loaded):
            exec(compile(data, path.name, 'exec'), vars(module))
        loaded[name] = module
    return loaded['learning'], loaded['encoder_graph']


def batch():
    frames, results, audit = recorded.capture('a')
    stage = recorded.stream.stage
    created = []

    def intercept(*args):
        created.append(stage(*args))
        return created[0]

    with patch.object(recorded.stream, 'stage', intercept):
        proof, _ = recorded.trial(frames, results, False, False)
    require(len(created) == 1 and proof['rollout'] == recorded.ROLLOUT['a'], 'Wrong rollout')
    layout, = created
    return layout, results, audit


def fingerprint(state):
    digest = sha256()
    def bind(item):
        if torch.is_tensor(item):
            digest.update(str((item.dtype, item.shape)).encode())
            digest.update(item.detach().cpu().numpy().tobytes())
        elif isinstance(item, dict):
            for key in sorted(item):
                bind(key)
                bind(item[key])
        elif isinstance(item, (list, tuple)):
            for child in item:
                bind(child)
        else:
            digest.update(repr(item).encode()+b'\0')
    bind(state)
    return digest.hexdigest()


def run(layout, mode, initial, *, render=future_overlay.render, blocks=1):
    from model import Policy
    learned, graph = modules(mode is not None, render=render)
    torch.manual_seed(902)
    rng = np.random.default_rng(902)
    model = Policy(initial['schema'], **initial['config'])
    model.load_state_dict(initial['model'])
    model.configure_indexing('padding')
    opt = torch.optim.AdamW(model.parameters())
    opt.load_state_dict(deepcopy(initial['optimizer']))
    cache = layout.cache
    if mode:
        cache.forecast = Forecast(blocks*model.width, mode, 'cpu')
    args = SimpleNamespace(queued_ppo=True, bucket=True, profile=True, length=16, batch=1024,
                           kl_penalty=.2, entropy=.003, bf16=False, audit_workers=12)
    plan = graph.Plan(layout, args, capture=False)
    logs = []
    for _ in range(2):
        with patch.object(learned, 'update', plan.update):
            logs.append(learned.epoch(model, opt, cache.sequences[:16], args, rng, rl=True, resident=cache))
        del cache._submitted
    if mode:
        cache.forecast.snapshot(0)
        del cache.forecast
    return dict(model=fingerprint(model.state_dict()), optimizer=fingerprint(opt.state_dict()), passes=logs)


def main():
    torch.set_num_threads(1)
    raw = (ROOT/'weights'/(PARENT+'.pt')).read_bytes()
    require(sha256(raw).hexdigest() == PARENT, 'Unexpected E859 parent')
    initial = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    require(initial['metadata']['teacher_free'] is True and initial['optimizer'], 'Wrong history')
    future_overlay.render('native.py', (SOURCE/'native.py').read_bytes())
    modules(False)
    modules(True)
    layout, results, audit = batch()
    control = run(layout, None, initial)
    labels = future_menu.stage(layout.cache, results)
    print(json.dumps(dict(rows=audit['rows'], labels=labels)), flush=True)
    probe = run(layout, 'probe', initial)
    shared = run(layout, 'shared', initial)
    for key in ('model', 'optimizer'):
        require(control[key] == probe[key] and shared[key] != control[key], 'Unexpected PPO influence')
    for a, b, c in zip(control['passes'], probe['passes'], shared['passes'], strict=True):
        require(a == {k: v for k, v in b.items() if k != 'forecast'}
                and b['forecast']['eligible'] == c['forecast']['eligible'] > 0
                and b['forecast']['steps'] == c['forecast']['steps'], 'Unmatched forecasts')
    print(json.dumps(dict(parent=PARENT, probe=probe, shared=shared), allow_nan=False))


if __name__ == '__main__':
    main()
