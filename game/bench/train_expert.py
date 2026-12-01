"""Small deterministic CPU MLPs for engine search. No inference dependency on torch.

python3 bench/train_expert.py /tmp/training.jsonl data/expert.json
"""
import argparse
import copy
import hashlib
import json
from collections import Counter
from pathlib import Path

import torch
from torch import nn

parser = argparse.ArgumentParser()
parser.add_argument('games')
parser.add_argument('out')
parser.add_argument('--ready-only', action='store_true', help='fit the standalone card-aware Runner estimate')
args = parser.parse_args()
torch.set_num_threads(1)
torch.use_deterministic_algorithms(True)
names = ['runner'] if args.ready_only else ['runner', 'corp', 'remote', 'hq']
splits = [{k: [] for k in names} for _ in range(3)]
counts = [Counter() for _ in splits]
seen = set()
with open(args.games) as data:
    for line in data:
        g = json.loads(line)
        idx = int(hashlib.sha256(g['group'].encode()).hexdigest()[:8], 16) % 10
        split = 0 if idx < 8 else 1 if idx == 8 else 2
        tag = (g['group'], g['kind'])
        if tag in seen:
            raise ValueError(f"Duplicate training game {tag}")
        seen.add(tag)
        counts[split][g['kind']] += 1
        for name in names:
            rows = g['rows'][name]
            if name in ('runner', 'corp'):
                rows = [[int(g['win'] == name), *x] for x in rows]
            splits[split][name].extend(rows)
print("Game counts (train/validation/test)", *(dict(c) for c in counts))

def metrics(p, y):
    p = torch.clamp(p, 1e-6, 1-1e-6)
    return dict(brier=round(float(((p-y)**2).mean()), 5),
                logloss=round(float(nn.functional.binary_cross_entropy(p, y)), 5))

def fit(name, width):
    torch.manual_seed(791)
    train, valid, test = [torch.tensor(s[name], dtype=torch.float32) for s in splits]
    if min(len(x) for x in [train, valid, test]) < 10:
        raise ValueError("Need all three splits for " + name)
    size = train.shape[1] - 1
    model = nn.Sequential(nn.Linear(size, width), nn.ReLU(), nn.Linear(width, 1))
    opt = torch.optim.AdamW(model.parameters(), lr=.006, weight_decay=.02)
    loss = nn.BCEWithLogitsLoss()
    best, epoch_saved = float('inf'), 0
    for epoch in range(42):
        for idx in torch.randperm(len(train)).split(512):
            batch = train[idx]
            objective = loss(model(batch[:, 1:]).squeeze(1), batch[:, 0])
            opt.zero_grad()
            objective.backward()
            opt.step()
        with torch.no_grad():
            score = float(loss(model(valid[:, 1:]).squeeze(1), valid[:, 0]))
        if score < best - .0001:
            best, epoch_saved, saved = score, epoch, copy.deepcopy(model.state_dict())
        if epoch - epoch_saved >= 5:
            break
    model.load_state_dict(saved)
    y = test[:, 0]
    with torch.no_grad():
        pred = torch.sigmoid(model(test[:, 1:]).squeeze(1))
    ref = torch.full_like(y, train[:, 0].mean())
    stats = dict(rows=[len(x) for x in (train, valid, test)], epoch=epoch_saved+1,
                 constant=metrics(ref, y), test=metrics(pred, y))
    if name == 'remote':
        # The first 18 columns are the original remote belief inputs.
        old = json.loads((Path(__file__).parents[1]/'data/belief.json').read_text())
        h = torch.tensor(old['hidden'])
        inputs = test[:, 1:h.shape[1]]
        hidden = torch.relu(inputs @ h[:, :-1].T + h[:, -1])
        previous = torch.sigmoid(hidden @ torch.tensor(old['out']) + old['bias'])
        stats['previous'] = metrics(previous, y)
    print(name, json.dumps(stats))
    rounded = lambda xs: [round(float(a), 6) for a in xs]
    return dict(hidden=[rounded(w) + [round(float(b), 6)] for w, b in zip(saved['0.weight'], saved['0.bias'])],
                out=rounded(saved['2.weight'][0]), bias=round(float(saved['2.bias'][0]), 6))

payload = {'version': 1}
for target in names:
    payload[target] = fit(target, 24 if target in ('runner', 'corp') else 12)
Path(args.out).write_text(json.dumps(payload, separators=(',', ':'))+'\n')
