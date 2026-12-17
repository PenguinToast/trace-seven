"""Learn log density ratios for joint hidden assignments from frozen self-play.

For each public position, one assignment comes from the dealt game and the
others from the same legal proposal used in search. The correct class in this
contrastive task has probability proportional to p(assignment|view) / q(...).
Keep duplicate proposals, including accidental matches to the deal. No
candidate index, game ID, decision label or actual hidden state enters encode.
"""
import argparse
from collections import defaultdict
from dataclasses import dataclass
import hashlib
import json
import math
from pathlib import Path
import random
import sys

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from model import CATALOG, card_features


PRINTS = sorted(json.loads(CATALOG.read_text(encoding='utf8')), key=lambda c: c['id'])
IDS = [c['id'] for c in PRINTS]
AGENDA = np.array([False, *(c['type'] == 'agenda' for c in PRINTS)])


@dataclass
class Group:
    game: int | str
    decision: str
    state: np.ndarray
    board: np.ndarray
    slots: np.ndarray
    assignments: np.ndarray


def group(data):
    def array(values, columns):
        a = np.asarray(values)
        if (a.ndim != 2 or not len(a) or a.shape[1] != columns or a.dtype.kind not in 'iu'
                or a.min() < -32768 or a.max() > 32767):
            raise ValueError(f'Expected nonempty int16 rows of width {columns}')
        return a.astype(np.int16)

    state = array([data['state']], 48)[0]
    board = array(data['board'], 32)
    slots = array(data['slots'], 16)
    values = array([data['truth'], *data['alternatives']], len(slots))
    if (len(values) < 2 or values.min() <= 0 or values.max() > len(IDS)
            or board[:, 0].min() < 0 or board[:, 0].max() > len(IDS)):
        raise ValueError('Missing legal proposal or invalid card ID')
    if (state[0] not in (0, 1) or board[:, 1].min() < 1 or board[:, 1].max() > 29
            or not all(z in board[:, 1] for z in (1, 2))):
        raise ValueError('Expected a seat projection with both registrations')
    if (slots[:, 0].min() < 1 or slots[:, 0].max() > 5 or slots[:, 1:3].min() < 0
            or slots[:, 1:3].max() > len(board)):
        raise ValueError('Invalid slot or board pointer')
    hand = slots[:, 0] == 3
    if hand.any():
        if not (slots[hand] == slots[hand][0]).all():
            raise ValueError('Hand slots must be exchangeable')
        values[:, hand] = np.sort(values[:, hand], axis=1)
    return Group(data['game'], data['decision'], state, board, slots, values)


def load_data(path):
    info = json.loads(Path(str(path) + '.manifest.json').read_text(encoding='utf8'))
    required = {'teacher_free', 'seed', 'checkpoint', 'digest', 'games', 'observations', 'version', 'proposals'}
    if (not required.issubset(info) or type(info['teacher_free']) is not bool or not info['checkpoint']
            or info['games'] < 1 or info['observations'] < 1):
        raise ValueError('Incomplete self-play provenance')
    rows, digest = [], hashlib.sha256()
    with path.open('rb') as f:
        for i, line in enumerate(f, 1):
            digest.update(line)
            try:
                rows.append(group(json.loads(line)))
            except (ValueError, KeyError, TypeError) as exc:
                raise ValueError(f'{path} line {i}: {exc}') from exc
    if info['digest'] != digest.hexdigest() or len(rows) != info['observations']:
        raise ValueError('Manifest digest or observation count mismatch')
    if any(len(r.assignments) != info['proposals'] + 1 for r in rows):
        raise ValueError('Manifest proposal count mismatch')
    if len({r.game for r in rows}) > info['games']:
        raise ValueError('More observed games than recorded in the manifest')
    return rows, info


def check_split(training, heldout):
    if any(training[k] == heldout[k] for k in ('seed', 'digest')):
        raise ValueError('Held-out games must use a separate seed and file')
    if any(training[k] != heldout[k] for k in ('version', 'checkpoint', 'teacher_free', 'proposals')):
        raise ValueError('Held-out games must use the same frozen player and schema')


def batch(rows, device):
    b = len(rows)
    k, c = max(len(r.slots) for r in rows), max(len(r.assignments) for r in rows)
    board = np.zeros((b, max(len(r.board) for r in rows), 32), np.int16)
    slots = np.zeros((b, k, 16), np.int16)
    cards = np.zeros((b, c, k), np.int16)
    for i, r in enumerate(rows):
        board[i, :len(r.board)] = r.board
        slots[i, :len(r.slots)] = r.slots
        cards[i, :len(r.assignments), :len(r.slots)] = r.assignments
    return tuple(torch.from_numpy(a).to(device=device, dtype=torch.long)
                 for a in (np.stack([r.state for r in rows]), board, slots, cards))


class Generative(nn.Module):
    """An unordered sum of card/slot interactions with a nonlinear joint term."""
    def __init__(self, width=32, frozen=False):
        super().__init__()
        w = self.width = width
        if frozen:
            self.register_buffer('cards', torch.empty(len(IDS) + 1, w))
        else:
            self.register_buffer('features', card_features(IDS), persistent=False)
            self.text = nn.Linear(self.features.size(1), w, bias=False)
            self.residual = nn.Parameter(torch.randn(len(IDS), w) * .08)
        self.zone = nn.Embedding(30, w)
        self.kind = nn.Embedding(6, w)
        self.piece = nn.Linear(28, w)
        self.context = nn.Linear(48 + 4*w, w)
        self.slot = nn.Linear(13 + 2*w, w)
        self.mix = nn.Linear(w, w)
        self.out = nn.Linear(w, 1, bias=False)

    def table(self):
        if hasattr(self, 'cards'):
            return self.cards
        return F.pad((self.text(self.features[1:]) + self.residual).tanh(), (0, 0, 1, 0))

    def encode(self, state, board, slots, cards):
        # Four pools: each starting list weighted by copies, recent evidence,
        # and the remaining visible board. Columns 20/21 are board pointers.
        zone = board[..., 1]
        registration = (zone == 1) | (zone == 2)
        history = (zone == 19) | (zone == 20) | (zone >= 28)
        p = cards[board[..., 0]]
        fields = torch.cat([board[..., 2:20], board[..., 22:]], -1).float().asinh()
        rows = torch.where(registration[..., None], p, (p + self.zone(zone) + self.piece(fields)).tanh())
        count = board[..., 4]
        pool = torch.stack([(zone == 1)*count, (zone == 2)*count, history,
                            (zone > 2) & ~history], 1).float()
        pooled = (pool / pool.sum(-1, keepdim=True).clamp_min(1)) @ rows
        context = self.context(torch.cat([state.float().asinh(), pooled.flatten(1)], -1))
        links = F.pad(rows, (0, 0, 1, 0))
        index = torch.arange(len(state), device=state.device)[:, None]
        fields = torch.cat([slots[..., 3:].float().asinh(),
                            links[index, slots[..., 1]], links[index, slots[..., 2]]], -1)
        return (self.kind(slots[..., 0]) + context[:, None] + self.slot(fields)).tanh()

    def forward(self, state, board, slots, assignments):
        cards = self.table()
        queries = self.encode(state, board, slots, cards)
        # Each assignment is scored independently. Padding uses the zero card.
        pairs = queries[:, None] * cards[assignments]
        local = pairs.sum(-1) / math.sqrt(self.width)
        count = (slots[..., 0] != 0).sum(-1).float().sqrt()
        pooled = pairs.sum(-2) / count[:, None, None]
        joint = local.sum(-1) + self.out(self.mix(pooled).tanh()).squeeze(-1)
        return joint.masked_fill(assignments[..., 0] == 0, -torch.inf), local

    @torch.no_grad()
    def export(self, training, **metadata):
        # Fold the shared print projection into a single small inference table.
        params = {k: v.tolist() for k, v in self.state_dict().items()
                  if k not in ('text.weight', 'residual')}
        params['cards'] = self.table().tolist()
        return dict(version=1, width=self.width, cardIds=IDS, params=params,
                    training=training, **metadata)

    @classmethod
    def restore(cls, model):
        if model['version'] != 1 or model['cardIds'] != IDS:
            raise ValueError('Model version or catalog mismatch')
        net = cls(model['width'], frozen=True)
        net.load_state_dict({k: torch.tensor(v) for k, v in model['params'].items()})
        return net.eval()


def loss(net, inputs):
    joint, local = net(*inputs)
    # Auxiliary contrast for each present zone. Keep hand copies together.
    kind = inputs[2][..., 0]
    mask = kind[:, :, None] == torch.arange(1, 6, device=kind.device)
    per_zone = (local @ mask.float()).masked_fill(joint.isneginf()[..., None], -torch.inf)
    present = mask.any(1)
    aux = -(per_zone.log_softmax(1)[:, 0] * present).sum() / present.sum()
    return -joint.log_softmax(1)[:, 0].mean() + .2 * aux


def slices(row):
    """A hand is one multiset. Other predictions refer to a single position."""
    hand = np.flatnonzero(row.slots[:, 0] == 3)
    if len(hand):
        yield ('hq' if row.state[0] else 'grip'), hand
    for i, s in enumerate(row.slots):
        if s[0] == 3:
            continue
        name = {1: 'ice', 2: 'remote' if s[8] else 'central_root', 4: 'rd', 5: 'stack'}[int(s[0])]
        yield name, [i]


def history_keys(row):
    z = row.board[:, 1]
    yield 'history/remembered' if np.isin(z, [19, 20, 28]).any() else 'history/no_remembered_cards'
    # Nonexclusive indicators from the last 12 projected events (hypotheses.ts).
    events = row.board[z == 29]
    codes = set(events[:, 4])
    for code, name in ((2, 'install'), (6, 'shuffle'), (7, 'reveal'), (10, 'run'), (12, 'score'), (13, 'steal')):
        if code in codes:
            yield f'recent/{name}'
    if events[:, 8].any():
        yield 'recent/access'


def marginal(values, weights):
    # The outcome is a uniformly chosen hidden copy at this location. For
    # hands, average over the actual multiset instead of matching sorted IDs.
    cards = values[1:]
    p = np.bincount(cards.ravel(), weights=np.repeat(weights, cards.shape[1]),
                    minlength=len(IDS) + 1) / cards.shape[1]
    brier = 1 + p @ p - 2*p[values[0]].mean()
    any_agenda = AGENDA[values].any(axis=1)
    return brier, (weights @ any_agenda[1:] - float(any_agenda[0])) ** 2


def softmax(x):
    e = np.exp(x - x.max())
    return e / e.sum()


@torch.inference_mode()
def evaluate(net, rows, batch_size, device, predictions=None, breakdown=False):
    net.eval()
    joint = defaultdict(lambda: np.zeros(6))
    zones = defaultdict(lambda: np.zeros(7))
    for i in range(0, len(rows), batch_size):
        chunk = rows[i:i+batch_size]
        logits, _ = net(*batch(chunk, device))
        for row, scores in zip(chunk, logits.double().cpu().numpy()):
            scores = scores[:len(row.assignments)]
            if predictions:
                print(json.dumps(dict(game=row.game, decision=row.decision, logits=scores.tolist()),
                                 allow_nan=False), file=predictions)
            # Rank includes the truth for the contrastive diagnostic only.
            # Calibration and ESS use independent proposal draws exclusively.
            nll = np.logaddexp.reduce(scores) - scores[0]
            top = scores == scores.max()
            proposal = scores[1:]
            weights = softmax(proposal)
            uniform = np.full_like(weights, 1 / len(weights))
            side = 'runner' if row.state[0] else 'corp'
            events = int((row.board[:, 1] == 29).sum())
            groups = ('all', f'side/{side}', f'decision/{row.decision}', *history_keys(row))
            for key in (*groups, f'events/{events}'):
                joint[key] += [1, nll, math.log(len(scores)), top[0]/top.sum(),
                               1 / len(scores), 1 / (len(weights) * (weights @ weights))]
            for name, indexes in slices(row):
                values = row.assignments[:, indexes]
                brier, agenda = marginal(values, weights)
                base, base_agenda = marginal(values, uniform)
                coverage = (values[0, :, None] == values[1:].ravel()).any(1).mean()
                stats = np.array([1, brier, base, agenda, base_agenda, AGENDA[values[0]].any(), coverage])
                for key in groups if breakdown else ('all',):
                    zones[key, name] += stats
                    if name in ('ice', 'remote', 'central_root'):
                        age = 'new_' if row.slots[indexes[0], 5] == 0 else 'older_'
                        zones[key, age + name] += stats
    result = {}
    for key, (n, nll, baseline, top, chance, ess) in sorted(joint.items()):
        result[key] = dict(n=int(n), nll=nll/n, uniform_nll=baseline/n, gain_nats=(baseline-nll)/n,
                           top1=top/n, chance=chance/n, ess_fraction=ess/n)
    by_zone = defaultdict(dict)
    for (key, name), (n, brier, base, agenda, base_agenda, rate, coverage) in sorted(zones.items()):
        value = dict(n=int(n), brier=brier/n, uniform_brier=base/n, target_coverage=coverage/n)
        if name in ('hq', 'rd', 'remote', 'new_remote', 'older_remote'):
            value.update(agenda_rate=rate/n, agenda_brier=agenda/n, uniform_agenda_brier=base_agenda/n)
        by_zone[key][name] = value
    report = dict(joint=result, zones=by_zone.pop('all'))
    if breakdown:
        report['breakdown'] = dict(by_zone)
    return report


def report(**values):
    print(json.dumps(values, allow_nan=False), flush=True)


def fit(args):
    train, training = load_data(args.data)
    heldout, validation = load_data(args.validation)
    check_split(training, validation)
    rng = random.Random(args.seed)
    torch.manual_seed(args.seed)
    net = Generative(args.width).to(args.device)
    opt = torch.optim.AdamW(net.parameters(), lr=args.lr)
    for epoch in range(1, args.epochs + 1):
        rng.shuffle(train)
        total = torch.zeros((), device=args.device)
        for i in range(0, len(train), args.batch):
            rows = train[i:i+args.batch]
            opt.zero_grad(set_to_none=True)
            objective = loss(net, batch(rows, args.device))
            objective.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.)
            opt.step()
            total += objective.detach() * len(rows)
        report(epoch=epoch, objective=total.item()/len(train))
    model = net.export(training, validation=validation, epochs=args.epochs, lr=args.lr,
                       seed=args.seed, batch=args.batch)
    metrics = evaluate(Generative.restore(model).to(args.device), heldout, args.batch,
                       args.device, breakdown=args.breakdown)
    with args.output.open('x', encoding='utf8') as f:
        json.dump(model, f, separators=(',', ':'), allow_nan=False)
    report(output=str(args.output), validation=validation, **metrics)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest='command', required=True)
    train = sub.add_parser('fit')
    test = sub.add_parser('evaluate')
    for cmd in (train, test):
        cmd.add_argument('data', type=Path)
        cmd.add_argument('--device', default='cuda' if torch.cuda.is_available() else 'cpu')
        cmd.add_argument('--batch', type=positive, default=256)
        cmd.add_argument('--breakdown', action='store_true', help='Stratify zone scores by history, decision and seat')
    train.add_argument('--validation', type=Path, required=True)
    train.add_argument('--output', type=Path, required=True)
    train.add_argument('--epochs', type=positive, default=6)
    train.add_argument('--width', type=positive, default=32)
    train.add_argument('--lr', type=float, default=.003)
    train.add_argument('--seed', type=int, default=17)
    test.add_argument('--model', type=Path, required=True)
    test.add_argument('--predictions', type=Path)
    args = p.parse_args()
    if args.command == 'fit':
        if args.output.exists():
            p.error('Output already exists')
        fit(args)
    else:
        rows, info = load_data(args.data)
        model = json.loads(args.model.read_text(encoding='utf8'))
        check_split(model['training'], info)
        net = Generative.restore(model).to(args.device)
        if args.predictions:
            with args.predictions.open('x', encoding='utf8') as f:
                metrics = evaluate(net, rows, args.batch, args.device, f, args.breakdown)
        else:
            metrics = evaluate(net, rows, args.batch, args.device, breakdown=args.breakdown)
        report(model=str(args.model), validation=info, **metrics)


if __name__ == '__main__':
    main()
