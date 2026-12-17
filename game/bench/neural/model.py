"""One deck-conditioned policy for both sides. Only seat-visible tensors enter forward()."""
import hashlib
import json
import re
import subprocess
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

from collect import SIM

STATE, BOARD, ACTION = 48, 20, 24
CATALOG = Path(__file__).resolve().parents[2] / 'data' / 'cards.json'


def schema():
    spec = json.loads(subprocess.check_output([*SIM, 'schema']))
    if spec['dimensions'] != dict(state=STATE, board=BOARD, actions=ACTION):
        raise ValueError('Update tensor layout for the new encoder')
    return spec


def card_features(ids):
    """Shared bag of rules tokens plus printed stats, independent of tournament bans."""
    prints = {c['id']: c for c in json.loads(CATALOG.read_text(encoding='utf8'))}
    rows = []
    for key in ids:
        c = prints[key]
        text = ' '.join([c['text'], *(f['text'] for f in c['faces'])]).lower()
        tokens = re.findall(r'\[\w+\]|\w+|[+−→]', text)
        fields = {field + '=' + c[field]: 1. for field in ('side', 'type', 'faction')}
        fields.update({'subtype=' + t: 1. for t in c['subtypes']})
        for stat in ('cost', 'strength', 'trash', 'advancement', 'points', 'memory', 'link', 'influence'):
            fields[stat] = -0.5 if c[stat] is None else c[stat] / 5.
        fields['unique'] = float(c['unique'])
        for t in tokens:
            fields['word=' + t] = fields.get('word=' + t, 0.) + 1. / len(tokens) ** .5
        rows.append(fields)
    vocab = {k: i for i, k in enumerate(sorted(set().union(*rows)))}
    table = torch.zeros(len(ids) + 1, len(vocab))
    for i, row in enumerate(rows, 1):
        for name, weight in row.items():
            table[i, vocab[name]] = weight
    return table


def batch_rows(rows, device):
    """One transfer for a variable-size batch. The label tail is read only by the trainer."""
    n = len(rows)
    b = max(int(row[0]) for row in rows)
    a = max(int(row[1]) for row in rows)
    start = 4 + STATE
    split = start + b * BOARD
    end = split + a * ACTION
    buf = np.zeros((n, end), dtype=np.int16)
    for dst, row in zip(buf, rows):
        middle = start + int(row[0]) * BOARD
        length = int(row[1]) * ACTION
        dst[:middle] = row[:middle]
        dst[split:split + length] = row[middle:middle + length]
    x = torch.from_numpy(buf[:, 4:]).to(device=device, dtype=torch.int32)
    return (x[:, :STATE], x[:, STATE:split - 4].view(n, b, BOARD), x[:, split - 4:].view(n, a, ACTION))


class Block(nn.Module):
    """Cross-attend a small bank of queries to all pieces or to one another."""
    def __init__(self, w):
        super().__init__()
        self.query = nn.Linear(w, w)
        self.kv = nn.Linear(w, 2 * w)
        self.out = nn.Linear(w, w)
        self.norm = nn.LayerNorm(w)
        self.ff = nn.Sequential(nn.LayerNorm(w), nn.Linear(w, 4 * w), nn.GELU(), nn.Linear(4 * w, w))

    def forward(self, x, source=None, valid=None):
        def heads(t):
            return t.unflatten(-1, (8, -1)).transpose(1, 2)
        q = self.norm(x)
        k, v = self.kv(q if source is None else source).chunk(2, dim=-1)
        mask = None if valid is None else valid[:, None, None, :]
        result = F.scaled_dot_product_attention(heads(self.query(q)), heads(k), heads(v), mask)
        x = x + self.out(result.transpose(1, 2).flatten(2))
        return x + self.ff(x)


class Policy(nn.Module):
    def __init__(self, spec, width=256, depth=4):
        super().__init__()
        if width % 8 or width < 8 or depth < 1:
            raise ValueError('Use a positive depth and width divisible by eight')
        w = self.width = width
        self.config = dict(width=w, depth=depth)
        self.spec = spec
        table = card_features(spec['cardIds'])
        self.catalog_hash = hashlib.sha256(table.numpy().tobytes()).hexdigest()
        self.register_buffer('prints', table, persistent=False)
        self.design = nn.Embedding(table.size(0), w, padding_idx=0)
        self.text = nn.Linear(table.size(1), w, bias=False)
        self.zone = nn.Embedding(32, w, padding_idx=0)
        self.kind = nn.Embedding(128, w, padding_idx=0)
        self.state = nn.Linear(STATE, w)
        self.piece = nn.Linear(BOARD - 2, w)
        self.option = nn.Linear(ACTION - 4, w)
        self.input_norm = nn.LayerNorm(w)
        self.queries = nn.Parameter(torch.randn(8, w) * .2)
        self.blocks = nn.ModuleList(Block(w) for _ in range(depth))
        self.history = nn.GRU(w, w, batch_first=True)
        self.context = nn.Sequential(nn.Linear(2 * w, w), nn.LayerNorm(w))
        self.source = nn.Linear(w, w, bias=False)
        self.target = nn.Linear(w, w, bias=False)
        self.readout = Block(w)
        self.policy = nn.Sequential(nn.LayerNorm(w), nn.Linear(w, w), nn.GELU(), nn.Linear(w, 2))
        self.value = nn.Sequential(nn.Linear(w, w), nn.GELU(), nn.Linear(w, 2), nn.Tanh())
        self.belief = nn.Sequential(nn.Linear(w, w // 2), nn.GELU(), nn.Linear(w // 2, 1))

    @property
    def device(self):
        return self.queries.device

    def forward(self, state, board, actions, hidden):
        # No positional embeddings on sets. Preserve actual ice and deck
        # positions explicitly. A zero pointer is a missing source or target.
        side = state[:, :1].long()
        n = state.shape[0]
        cards = self.design.weight + self.text(self.prints) * 8.
        pieces = cards[board[:, :, 0]] + self.zone(board[:, :, 1]) + self.piece(board[:, :, 2:].float().asinh())
        pieces = self.input_norm(pieces)
        legal = actions[:, :, 1] != 0
        moves = cards[actions[:, :, 0]] + self.kind(actions[:, :, 1]) + self.option(actions[:, :, 4:].float().asinh())
        options = torch.cat([pieces, self.input_norm(moves)], 1)
        valid = torch.cat([board[:, :, 1] != 0, legal], 1)
        z = self.queries + self.state(state.float().asinh())[:, None]
        for i, block in enumerate(self.blocks):
            z = block(z, options, valid) if i % 2 == 0 else block(z)
        current = z.mean(1)
        # A batch is one step per seat in the arena, or a batch of contiguous
        # seat histories flattened in sequence-major order during training.
        past, final = self.history(current.reshape(len(hidden), -1, self.width), hidden.unsqueeze(0))
        context = self.context(torch.cat([current, past.reshape(n, self.width)], 1))
        address = F.pad(pieces, (0, 0, 1, 0))
        def lookup(index):
            return address.gather(1, actions[:, :, index:index+1].long().expand(-1, -1, self.width))
        moves = moves + self.source(lookup(2)) + self.target(lookup(3)) + context[:, None]
        scores = self.policy(self.readout(moves, z))
        logits = scores.gather(2, side[:, None].expand(-1, scores.size(1), -1)).squeeze(2).float()
        value = self.value(context).gather(1, side).squeeze(1).float()
        belief = self.belief(pieces + context[:, None]).squeeze(2).float()
        return logits.masked_fill(~legal, -torch.inf), value, belief, final[0].float()


def save(path, model, optimizer, step):
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_suffix('.partial')
    torch.save(dict(schema=model.spec, catalog_hash=model.catalog_hash, config=model.config,
                    step=step, model=model.state_dict(), optimizer=optimizer.state_dict()), temp)
    temp.replace(path)


def load(path, spec, device):
    checkpoint = torch.load(path, map_location='cpu', weights_only=True)
    if checkpoint['schema'] != spec:
        raise ValueError('Incompatible card vocabulary or encoder')
    model = Policy(spec, **checkpoint['config'])
    if model.catalog_hash != checkpoint['catalog_hash']:
        raise ValueError('Printed card features changed')
    model.load_state_dict(checkpoint['model'])
    return model.to(device), checkpoint
