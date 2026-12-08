"""Train a small public-observation classifier. Requires CPU PyTorch for fitting only.

node --experimental-strip-types league.ts collect fit 36 mix,mix > fit.jsonl
python3 bench/train.py fit.jsonl data/belief.json
"""
import argparse
import copy
import json
import torch

parser = argparse.ArgumentParser()
parser.add_argument("data")
parser.add_argument("output")
parser.add_argument("--board-only", action="store_true", help="Compare the original 18 inputs on the same deals")
args = parser.parse_args()
torch.set_num_threads(1)
torch.manual_seed(6)
torch.use_deterministic_algorithms(True)
fit, valid = [], []
decks = set()
games = 0
with open(args.data) as feed:
    for line in feed:
        game = json.loads(line)
        if game.get("split", "train") != "train":
            raise ValueError("Do not fit on held-out Worlds lists")
        games += 1
        decks.add(game["c"])
        # The unit of splitting is an entire deal, never a decision.
        rows = game["rows"]
        (valid if game["i"] % 5 == 3 else fit).extend([r[:19] for r in rows] if args.board_only else rows)
print(f"Corp lists {sorted(decks)}, games {games}, fit {len(fit)}, validation {len(valid)}")
data = torch.tensor(fit,dtype=torch.float32)
check = torch.tensor(valid,dtype=torch.float32)
net = torch.nn.Sequential(torch.nn.Linear(data.shape[1]-1,16),torch.nn.ReLU(),torch.nn.Linear(16,1))
optimizer = torch.optim.AdamW(net.parameters(), lr=0.008,weight_decay=0.03)
loss_fn = torch.nn.BCEWithLogitsLoss()
best, best_epoch = float("inf"), 0
for epoch in range(60):
    for idx in torch.randperm(len(data)).split(256):
        b = data[idx]
        loss = loss_fn(net(b[:,1:]).squeeze(1),b[:,0])
        optimizer.zero_grad()
        loss.backward()
        optimizer.step()
    with torch.no_grad():
        val=loss_fn(net(check[:,1:]).squeeze(1),check[:,0]).item()
    if val < best:
        best, best_epoch = val, epoch
        weights = copy.deepcopy(net.state_dict())
    if epoch-best_epoch>=7: break

# Save a simple empirical reference using just protection and advancement.
buckets=[[] for _ in range(4)]
for y,*x in fit:
    buckets[2*int(x[0]>0)+int(x[4]>0)].append(y)
prior=data[:,0].mean().item()
rounded=lambda xs:[round(x,6) for x in xs]
payload = dict(
    format={19: 1, 25: 2}[data.shape[1]], bias=round(weights["2.bias"].item(),6),
    hidden=[rounded(w+[b]) for w,b in zip(weights["0.weight"].tolist(),weights["0.bias"].tolist())],
    out=rounded(weights["2.weight"].tolist()[0]),
    reference=rounded([(sum(ys)+prior)/(len(ys)+1) for ys in buckets]),
    prior=round(prior,6),
)
print(f"Epoch {best_epoch+1}, validation log loss {best:.5f}, prior {prior:.4f}")
with open(args.output,'w') as out:
    json.dump(payload,out,separators=(',', ':'))
    out.write("\n")

