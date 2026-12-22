"""E1332. Contrast supervision on paired future Runner resources.

Train only on the three old E1295 draws of fit registrations. Evaluate
the same pre-action options on the five E1326 held draws. Run on CPU
from operator game/ after menu_context_capture.py.
"""
from copy import deepcopy
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import turn_resources as t
from turn_resources import menu, atoms, delayed_state

panel = atoms.panel
ARMS = ('detached', 'levels', 'contrast')
SEEDS = (1332, 2332, 3332, 4332, 5332)


def options(folder, index, slot, active, x):
    entries, moves, features, p = panel.query.queries(folder, panel.paired.visible.PINS, include_fit=True)
    require(entries == list(zip(slot[active], index[active], strict=True)), 'Changed offer order')
    data, _ = menu.capture.plan_fit.sources(folder)
    widths = []
    for learner in range(4):
        _, _, roots = panel.paired.visible.source(folder, learner)
        widths.extend(len(r['scores']) for r in roots if r)
    context, lookup = menu.inputs(folder, data, entries, np.asarray(widths), include_fit=True)
    z = torch.cat([features, context[lookup, :features.size(1)]], dim=-1)
    offered = z[torch.arange(len(z))[:, None], moves]
    gap = offered[:, 0, :192].double()-offered[:, 1, :192].double()
    require(np.array_equal(gap.numpy(), x[active]), 'Different actions from E1238')
    return offered, atoms.means(z, p)[:, None]


def later(folder, active, scores):
    parts = [delayed_state.read(folder, i, pin) for i, pin in enumerate(t.CAPTURES)]
    require(np.array_equal(np.concatenate([p['active'] for p in parts]), active),
            'Changed intervention mask')
    def stack(key):
        return np.concatenate([p[key] for p in parts], axis=1)
    require(np.array_equal(stack('wins'), scores[:3, ..., 2]), 'Changed paired draws')
    seen = stack('seen')[..., 1:].all(2)
    levels = np.arcsinh(stack('states')[:, :, :, 1:].astype(float))
    return seen, levels


def normalize(levels, seen, current):
    """Fit-only draws, roots, actions, time points and fields."""
    y = levels-current.asinh()[None, :, None, None, :]
    mask = seen[:, :, None, :, None]
    require(y.ndim == 5 and y.shape[2:4] == (2, 2) and seen.shape == (*y.shape[:2], 2)
            and seen.any(dim=(0, 1)).all() and torch.isfinite(y).all(), 'Missing training window')
    scale = ((y.square()*mask).sum((0, 1, 2))/(2*seen.sum((0, 1))[:, None])).sqrt().clamp_min(.1)
    return y*mask/scale, scale


def error_terms(error, seen):
    """Per-arm MSE = squared midpoint error + squared half-gap error."""
    middle = (error[:, :, 0]+error[:, :, 1])*.5
    contrast = (error[:, :, 0]-error[:, :, 1])*.5

    def loss(x):
        return (x.square().mean(-1)*seen).sum()/seen.sum().clamp_min(1)
    return loss(middle), loss(contrast)


class Gap(t.Resources):
    def __init__(self):
        super().__init__(192+menu.WIDTH, torch.ones_like(atoms.SUPPORT))
        self.output = nn.Linear(32, 1, bias=False)
        nn.init.zeros_(self.output.weight)

    def predict(self, offered, mean, *, detach=False):
        h = self.hidden(offered, mean)
        v = self.output(h)
        return v[:, 0, 0]-v[:, 1, 0], self.forecast(h.detach() if detach else h)


def learn(offered, mean, gaps, levels, seen, seed):
    """One value loss per eligible root including all truncated games."""
    scale = gaps.square().mean().sqrt()
    require(len(gaps) == len(offered) and scale > 0, 'Bad two-round target')
    current = offered[:, 0, 192:192+menu.STATE][:, t.FIELDS]
    target, rms = normalize(levels, seen, current)
    torch.manual_seed(seed)
    control = Gap()
    models = {name: deepcopy(control) for name in ARMS}
    optim = torch.optim.AdamW([p for net in models.values() for p in net.parameters()], lr=.002)
    for _ in range(16):
        for rows in torch.randperm(len(gaps)).split(128):
            optim.zero_grad()
            for name, net in models.items():
                value, resources = net.predict(offered[rows], mean[rows], detach=name == 'detached')
                middle, contrast = error_terms(resources[None]-target[:, rows], seen[:, rows])
                value_loss = (value-gaps[rows]/scale).square().mean()
                (value_loss+contrast+(middle if name != 'contrast' else 0)).backward()
            optim.step()
    return models, rms, scale


@torch.inference_mode()
def predict(models, rms, scale, offered, mean):
    values, effects = {}, {}
    for name, net in models.items():
        choice, resource = net.predict(offered, mean)
        values[name] = (choice*scale).double().numpy()
        effects[name] = ((resource[:, 0]-resource[:, 1])*rms).double().numpy()
    return values, effects


def compare(values, effects, pair, eligible, gaps, seen, levels):
    evidence = seen.all(0), levels[:, :, 0]-levels[:, :, 1]
    result = {}
    for first, second in (('levels', 'contrast'), ('detached', 'contrast'), ('detached', 'levels')):
        score = panel.score(pair, eligible, gaps[..., 2], gaps[..., 1], values[first], values[second])
        scores = t.quality(pair, eligible, evidence, (effects[first], effects[second]))
        score[first], score[second] = score.pop('raw'), score.pop('adjusted')
        for item in scores.values():
            item[first], item[second] = item.pop('detached'), item.pop('shared')
        switches = (values[first] < 0).astype(float)-(values[second] < 0)
        fresh = np.zeros(len(eligible))
        fresh[eligible] = switches*gaps[3:, eligible, 2].mean(0)
        score['last_two'] = pair.estimate(100*fresh, np.ones_like(eligible))
        result[second+'_vs_'+first] = dict(play=score, resources=scores)
    return result


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    index, slot, active, x, scores, _, _ = panel.paired.load(folder, panel.PINS)
    held = index % 3 == 0
    fit, test = ~held & active, held & active
    require(fit.sum() == 1118 and test.sum() == 557, 'Changed E1238 split')
    offered, mean = options(folder, index, slot, active, x)
    seen, levels = later(folder, active, scores)
    gaps = scores[:, :, 0]-scores[:, :, 1]
    train_data = (offered[fit[active]], mean[fit[active]], torch.tensor(gaps[:3, fit, 1].mean(0)).float(),
                  torch.from_numpy(levels[:, fit]).float(), torch.from_numpy(seen[:, fit]))
    pair = panel.Paired(index[held], slot[held])
    validation = (pair, active[held], gaps[:, held], seen[:, held], levels[:, held])
    reports, additional = {}, []
    for seed in SEEDS:
        trained = learn(*train_data, seed)
        forecasts = predict(*trained, offered[test[active]], mean[test[active]])
        reports[str(seed)] = compare(*forecasts, *validation)
        if seed != SEEDS[0]:
            additional.append(forecasts)
    ensemble = [{k: np.mean([row[k] for row in heads], axis=0) for k in ARMS}
                for heads in zip(*additional, strict=True)]
    reports['additional_mean'] = compare(*ensemble, *validation)
    return dict(training=seen[:, fit].sum((0, 1)).tolist(), results=reports)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
