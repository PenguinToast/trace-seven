"""Fit a small pairwise ranker from matched, completed game branches.

The loss averages within each decision, so a position with many winning
alternatives does not dominate the model. One split per deal across all modes.
"""
import argparse
import copy
import hashlib
import json
from pathlib import Path

import torch
from torch import nn

parser = argparse.ArgumentParser()
parser.add_argument('input')
parser.add_argument('output')
args = parser.parse_args()
torch.manual_seed(713)
torch.set_num_threads(1)
torch.use_deterministic_algorithms(True)
split = [[], [], []]
seen = set()
with open(args.input) as f:
    for line in f:
        d = json.loads(line)
        ref = (d['group'], d['mode'], d['turn'])
        if ref in seen:
            raise ValueError(f'duplicate position {ref}')
        seen.add(ref)
        bucket = int(hashlib.sha256(d['group'].encode()).hexdigest()[:8], 16) % 10
        split[0 if bucket < 8 else 1 if bucket == 8 else 2].append(d)
width = 12
dim = len(split[0][0]['rows'][0]['x'])

def batch(records):
    x = torch.zeros(len(records), width, dim)
    win = torch.zeros(len(records), width)
    valid = torch.zeros_like(win)
    for i, r in enumerate(records):
        n = len(r['rows'])
        x[i, :n] = torch.tensor([row['x'] for row in r['rows']])
        valid[i, :n] = 1
        win[i, :n] = torch.tensor([row['y'] for row in r['rows']])
    pairs = win.unsqueeze(2) * (valid-win).unsqueeze(1)
    useful = pairs.sum((1, 2)) > 0
    w = pairs / pairs.sum((1, 2), keepdim=True).clamp(min=1)
    return x, w, useful

train, val, test = [batch(s) for s in split]
for name, rows, (_, _, useful) in zip(['train', 'validation', 'test'], split, [train, val, test]):
    print(name, 'groups', len({r['group'] for r in rows}), 'positions', len(rows),
          'mixed outcomes', int(useful.sum()), 'completed branches', sum(len(r['rows']) for r in rows))
    if useful.sum() < 10:
        raise ValueError('Need more differing outcomes in each split')

model = nn.Sequential(nn.Linear(dim, 32), nn.ReLU(), nn.Linear(32, 1, bias=False))
opt = torch.optim.AdamW(model.parameters(), lr=.006, weight_decay=.025)

def loss(x, weights):
    z = model(x).squeeze(-1)
    return (nn.functional.softplus(z.unsqueeze(1) - z.unsqueeze(2)) * weights).sum((1, 2)).mean()

x, w, use = train
indices = use.nonzero().flatten()
vx, vw, vu = val
best, saved, epoch_saved = float('inf'), None, 0
for epoch in range(55):
    model.train()
    for ix in indices[torch.randperm(len(indices))].split(128):
        opt.zero_grad()
        loss(x[ix], w[ix]).backward()
        opt.step()
    with torch.no_grad():
        score = float(loss(vx[vu], vw[vu]))
    if score < best - .00005:
        best, saved, epoch_saved = score, copy.deepcopy(model.state_dict()), epoch
    if epoch - epoch_saved >= 6:
        break
model.load_state_dict(saved)
model.eval()
print('best validation loss', round(best, 5), 'epoch', epoch_saved+1)

# At deployment the baseline and one high-priority tactical alternative stay
# in the menu. Here the unconstrained metric isolates the learned ordering.
tx, tw, tu = test
with torch.no_grad():
    scores = model(tx).squeeze(-1)
    pair_rate = (((scores.unsqueeze(2) > scores.unsqueeze(1)).float() * tw).sum((1, 2))[tu]).mean()
    print('test loss', round(float(loss(tx[tu], tw[tu])), 5), 'pair accuracy', round(float(pair_rate), 4))
    for mode in ['all', 'heist1', 'heist4', 'faction', 'advanced']:
        ns = recovered = any_win = prior = picked = stock = 0
        for j, d in enumerate(split[2]):
            if mode != 'all' and d['mode'] != mode:
                continue
            rows = d['rows']
            best_first = max(range(len(rows)), key=lambda i: float(scores[j, i]))
            top = sorted(range(1, len(rows)), key=lambda i: -float(scores[j, i]))[:4]
            ns += 1
            stock += rows[0]['y']
            picked += rows[best_first]['y']
            if rows[0]['y'] == 0:
                any_win += max(r['y'] for r in rows)
                recovered += max([rows[i]['y'] for i in top] or [0])
                prior += max(r['y'] for r in rows[:d['old']])
        print(mode, 'n', ns, 'top1 vs stock', picked, stock, 'rescuable at width 5 (ranked/prior/pool)', recovered, prior, any_win)
rounded = lambda a: [round(float(v), 7) for v in a]
weights = {
    'version': 1, 'dim': dim,
    'hidden': [rounded(w) + [round(float(b), 7)] for w, b in zip(saved['0.weight'], saved['0.bias'])],
    'out': rounded(saved['2.weight'][0]),
}
Path(args.output).write_text(json.dumps(weights, separators=(',', ':')) + '\n')
