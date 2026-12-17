"""Fit a small Runner adjustment to victories in exploratory self-play, separately from PPO."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import sys

import numpy as np
import torch
from torch.nn import functional as F
from torch.nn.utils.rnn import pad_sequence

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from controls import runtime_identity
from model import batch_rows, load, save, schema
from panel import digest
from routes import FEATURES, Routes
from train import make_optimizer, reference_hash
from workers import WorkerPool

SCALE = 16.


def decisions(state, actions):
    # No installed-card ids, targets, simulator labels or answers are needed
    # to choose where to explore. The entire legal main menu is sampled.
    return ((state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2) &
            (state[:, 24] == 0) & (actions[:, :, 1] == 3).any(-1))


class Explore(torch.nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model
        self.width, self.device, self.spec = model.width, model.device, model.spec

    def forward(self, state, board, actions, hidden):
        logits, *rest = self.model(state, board, actions, hidden=hidden)
        # Replace only live logits. Encounters, paid abilities, other choice
        # prompts and Corp turns retain the original sampling distribution.
        uniform = decisions(state, actions)[:, None] & torch.isfinite(logits)
        return logits.masked_fill(uniform, 0.), *rest


def winners(results, paths):
    if any(g.get('winner') not in ('runner', 'corp') for g in results):
        raise ValueError('A practice game failed to terminate')
    games = set()
    selected = []
    for path in paths:
        if path[0][0][4] != 1:
            continue
        if path.job in games:
            raise ValueError('Duplicate Runner trajectory')
        games.add(path.job)
        if results[path.job]['winner'] == 'runner':
            selected.extend((row, memory) for row, _, _, memory in path if row[1] > 1)
    if games != set(range(len(results))):
        raise ValueError('Expected a Runner trajectory for every practice game')
    return selected


@torch.no_grad()
def menus(model, examples):
    # Replay the frozen policy at its own recorded, pre-action memories.
    # The exploratory behavior probabilities are never treated as PPO data.
    head = Routes(model.spec['cardIds'])
    batches = []
    for i in range(0, len(examples), 128):
        rows, memory = zip(*examples[i:i+128])
        inputs = batch_rows(rows, model.device, model.spec)
        keep = decisions(inputs[0], inputs[2])
        if not keep.any():
            continue
        inputs = tuple(x[keep] for x in inputs)
        hidden = torch.from_numpy(np.stack(memory))[keep]
        base = model(*inputs, hidden=hidden)[0]
        masks = head.features(*inputs)
        for row, logits, mask in zip((r for r, good in zip(rows, keep) if good), base, masks, strict=True):
            n = int(row[1])
            if mask[:n].any():
                batches.append((logits[:n], mask[:n], int(row[2])))
    return batches


def fit(samples, ridge=1.):
    if not samples or not math.isfinite(ridge) or ridge <= 0:
        raise ValueError('Expected winning decisions and a positive penalty')
    logits, features, choices = zip(*samples)
    base = pad_sequence(logits, batch_first=True, padding_value=-torch.inf).double()
    x = pad_sequence(features, batch_first=True).double()
    y = torch.tensor(choices)
    beta = torch.zeros(len(FEATURES), dtype=torch.float64, requires_grad=True)
    opt = torch.optim.LBFGS([beta], line_search_fn='strong_wolfe', max_iter=60)

    def closure():
        opt.zero_grad()
        loss = F.cross_entropy(base + x @ beta, y, reduction='sum') + .5 * ridge * beta.square().sum()
        loss.backward()
        return loss

    before = float(closure().detach())
    opt.step(closure)
    beta = beta.detach().clamp(-SCALE + .01, SCALE - .01)
    after = float(F.cross_entropy(base + x @ beta, y, reduction='sum') + .5 * ridge * beta.square().sum())
    if not math.isfinite(after) or after > before + 1e-6:
        raise ValueError('Unsuccessful exploration fit')
    return dict(logits=dict(zip(FEATURES, beta.tolist())), eligible=len(choices),
                selected=(x[torch.arange(len(y)), y].sum(0).int().tolist()),
                offered=x.amax(1).sum(0).int().tolist(), loss_before=before, loss_after=after)


def export(model, checkpoint, path, report):
    # Keep every previous moment and register a fresh head last, exactly
    # as in --route-features. This optimizer has taken no additional steps.
    optimizer = make_optimizer(model, checkpoint, argparse.Namespace(
        reset_optimizer=False, route_features=False, lr=checkpoint['optimizer']['param_groups'][0]['lr']))
    model.enable_routes(SCALE)
    optimizer.param_groups[0]['params'].extend(model.routes.parameters())
    with torch.no_grad():
        shifts = torch.tensor([report['fit']['logits'][k] for k in FEATURES])
        model.routes.weight.copy_((shifts / SCALE).atanh() / 32.)
    metadata = dict(checkpoint['metadata'], route_exploration=report)
    save(path, model, optimizer, checkpoint['step'], **metadata)


def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(args.seed)
    model, checkpoint = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    if (model.routes is not None or 'hazard' in checkpoint or 'milestones' in checkpoint or
            checkpoint['metadata'].get('teacher_free') not in (True, False)):
        raise ValueError('Expected a normal supervised or scratch checkpoint before route fitting')
    model.eval()
    actor = Explore(model).eval()
    config = dict(pool='varied', seed=args.deals, parallel=128, workers=args.workers, maxSteps=3000,
                  runtime=args.runtime, binary=True, headless=True, selective=True)
    plan = dict(config=config, parent=digest(args.checkpoint), seed=args.seed, games_per_arm=args.games,
                ridge=args.ridge, runtime=runtime_identity(args.runtime), torch=str(torch.__version__),
                reference=reference_hash(), analysis=digest(Path(__file__)))
    args.directory.mkdir(parents=True, exist_ok=False)
    (args.directory / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    report = dict(plan=digest(args.directory / 'plan.json'), source=plan['parent'])
    samples = []
    with WorkerPool() as pool:
        for mode in ('installed', 'grip'):
            stats = Counter()
            for start in range(0, args.games, config['parallel']):
                jobs = [dict(index=i, runner='net', corp='net', practice=True)
                        for i in range(start, min(start + config['parallel'], args.games))]
                results, paths = play(dict(config, breakerPractice=mode), jobs, dict(net=actor),
                                      sample=True, record=True, pool=pool)
                batch = menus(model, winners(results, paths))
                stats.update(games=len(results), wins=sum(g['winner'] == 'runner' for g in results),
                             menus=len(batch))
                samples.extend(batch)
            report[mode] = dict(stats)
            print(mode, stats, flush=True)
    report['fit'] = fit(samples, args.ridge)
    path = args.directory / 'calibrated.pt'
    export(model, checkpoint, path, report)
    reload, state = load(path, model.spec, 'cpu')
    if state['metadata']['teacher_free'] != checkpoint['metadata']['teacher_free'] or not all(
            torch.equal(v, reload.state_dict()[k]) for k, v in model.state_dict().items()):
        raise ValueError('Did not reproduce the fitted weights and ancestry')
    print(json.dumps(report['fit'], allow_nan=False))
    (args.directory / 'report.json').write_text(json.dumps(dict(report, checkpoint=digest(path)),
                                                         indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--seed', type=int, default=17)
    parser.add_argument('--games', type=positive, default=512)
    parser.add_argument('--workers', type=positive, default=3)
    parser.add_argument('--deals', default='route-explore-a')
    parser.add_argument('--ridge', type=float, default=1.)
    run(parser.parse_args())
