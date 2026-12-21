"""Cross-fit single policy updates on real, matched or shuffled Corp lists.

No policy sends actions to a game. The reported gains are importance-weighted
surrogates on ordinary self-play and cannot establish actual playing strength.
"""
from collections import defaultdict
from dataclasses import dataclass
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from deck_response import group
from dual_report import require
from seat_transfer import partition


SHUFFLES = 8
TARGET = .0002
NAMES = ('list', 'constant', 'context', 'shuffled')


def assignments(pairs):
    """Group before using any learned features or outcome labels."""
    folds = partition(pairs)
    rng = np.random.default_rng(1050)
    halves = []
    donors = np.tile(np.arange(len(pairs)), (SHUFFLES, 1))
    for fold in folds:
        groups = defaultdict(lambda: defaultdict(list))
        for i in fold:
            deck = pairs[i][0]
            groups[group(deck)][tuple(sorted(deck['cards'].items()))].append(i)
        eligible = []
        for by_list in groups.values():
            # Rotate contiguous equal-list blocks far enough that no source
            # keeps the same cards. Omit groups with no possible derangement.
            n = sum(map(len, by_list.values()))
            width = max(map(len, by_list.values()))
            if 2*width > n:
                continue
            for shuffle in donors:
                keys = list(by_list)
                rng.shuffle(keys)
                ids = [i for k in keys for i in rng.permutation(by_list[k])]
                shift = int(rng.integers(width, n-width+1))
                shuffle[ids] = np.roll(ids, shift)
            eligible.extend(i for batch in by_list.values() for i in batch)
        require(eligible and all(sorted(row[eligible]) == sorted(eligible) for row in donors),
                'Incomplete matched substitution')
        halves.append(sorted(eligible))
    return halves, donors


def centered(pairs, pool, fit):
    """Remove the training mean for the identity. No held list enters a mean."""
    members = defaultdict(list)
    for i in fit:
        members[pairs[i][0]['identity']].append(i)
    means = {name: pool[ids].mean(0) for name, ids in members.items()}
    fallback = pool[fit].mean(0)
    return torch.stack([v-means.get(pair[0]['identity'], fallback)
                        for pair, v in zip(pairs, pool, strict=True)])


@dataclass
class Batch:
    # owner maps a voluntary decision to its game, menu maps an option to
    # the corresponding decision. All logits below are over legal moves.
    owner: torch.Tensor
    menu: torch.Tensor
    choice: torch.Tensor
    logp: torch.Tensor
    readout: torch.Tensor
    context: torch.Tensor
    gae: torch.Tensor
    terminal: torch.Tensor

    @staticmethod
    def make(games, ids):
        def cat(field):
            return torch.cat([getattr(games[i], field) for i in ids])
        lengths = cat('lengths')
        valid = lengths > 1
        options = valid.repeat_interleave(lengths)
        owner = torch.tensor(ids).repeat_interleave(torch.tensor([len(games[i].chosen) for i in ids]))[valid]
        menus = lengths[valid]
        menu = torch.arange(len(owner)).repeat_interleave(menus)
        choice = cat('chosen')[valid] + menus.cumsum(0) - menus
        require(len(owner) and torch.equal(menu[choice], torch.arange(len(owner))), 'Misaligned actions')
        logp = normalise(cat('logits')[options].double()[:, None], menu, len(owner)).squeeze(1)
        return Batch(owner, menu, choice, logp, cat('readout')[options], cat('context')[valid],
                     cat('gae')[valid].double(), cat('terminal')[valid].double())

    def features(self, pool, donors):
        # A static column for the true list, a bias and the shuffled vectors.
        # The E815 control varies by step and already includes its GRU history.
        vectors = torch.cat((pool[:, None], torch.ones_like(pool[:, None]), pool[donors.T]), dim=1)
        return vectors, self.context

    def gradient(self, vectors, context):
        # The direction is the exact empirical actor derivative at zero
        # head weights, including the softmax expectation over each menu.
        delta = self.readout[self.choice].double()
        delta.index_add_(0, self.menu, -self.readout.double()*self.logp.exp()[:, None])
        delta *= self.gae[:, None]
        by_game = delta.new_zeros((len(vectors), delta.size(1))).index_add_(0, self.owner, delta)
        fixed = torch.einsum('gw,gkw->kw', by_game, vectors.double())
        dynamic = (delta*context.double()).sum(0)
        return torch.cat((fixed[:2], dynamic[None], fixed[2:]))

    def changes(self, direction, vectors, context):
        # Avoid materializing [all actions, all permutations, width].
        coeff = torch.cat((vectors[:, :2], vectors[:, :1], vectors[:, 2:]), dim=1).double()*direction
        pieces = []
        for start in range(0, len(self.menu), 4096):
            sl = slice(start, start+4096)
            menu = self.menu[sl]
            weight = coeff[self.owner[menu]]
            weight[:, 2] = context[menu].double()*direction[2]
            pieces.append((weight*self.readout[sl, None].double()).sum(2))
        return torch.cat(pieces)

    def measure(self, changes, scale):
        logp = self.logp[:, None]
        diff = normalise(logp + changes*scale, self.menu, len(self.owner)) - logp
        kl = diff.new_zeros(len(self.owner), diff.size(1))
        kl.index_add_(0, self.menu, -logp.exp()*diff)
        return kl, diff[self.choice].expm1()

    def calibrate(self, changes):
        # Equal KL on fit menus only. Expand separately for each direction.
        lo = changes.new_zeros(changes.size(1))
        hi = lo+1
        for _ in range(28):
            under = self.measure(changes, hi)[0].mean(0) < TARGET
            if not under.any():
                break
            hi[under] *= 2
        require(not under.any(), 'Direction cannot move training policy')
        for _ in range(36):
            mid = (lo+hi)*.5
            under = self.measure(changes, mid)[0].mean(0) < TARGET
            lo, hi = torch.where(under, mid, lo), torch.where(under, hi, mid)
        require(torch.allclose(self.measure(changes, hi)[0].mean(0), hi.new_full(hi.shape, TARGET),
                               rtol=1e-5, atol=1e-10), 'Unequal fit budget')
        return hi


def normalise(logits, menu, n):
    shape = (n, logits.size(1))
    peak = logits.new_full(shape, -torch.inf)
    peak.scatter_reduce_(0, menu[:, None].expand_as(logits), logits, reduce='amax')
    stable = logits - peak[menu]
    denom = logits.new_zeros(shape).index_add_(0, menu, stable.exp())
    return stable - denom.log()[menu]


@torch.inference_mode()
def score(games, pairs):
    folds, donors = assignments(pairs)
    pool = torch.stack([g.pool for g in games])
    output = np.zeros((len(pairs), len(NAMES), 4), dtype=np.float64)
    for fit, held in (folds, folds[::-1]):
        cards = centered(pairs, pool, fit)
        train = Batch.make(games, fit)
        views = train.features(cards, donors)
        direction = train.gradient(*views)
        # Normalization only improves the scale search, leaving direction unchanged.
        direction /= direction.norm(dim=1, keepdim=True)
        scale = train.calibrate(train.changes(direction, *views))
        del train, views
        test = Batch.make(games, held)
        kl, ratio = test.measure(test.changes(direction, *test.features(cards, donors)), scale)
        metrics = torch.stack((torch.ones_like(kl), kl, ratio*test.gae[:, None],
                               ratio*test.terminal[:, None]), dim=2)
        require(metrics.isfinite().all(), 'Nonfinite forecast')
        totals = metrics.new_zeros((len(pairs), metrics.size(1), 4)).index_add_(0, test.owner, metrics)
        output += torch.cat((totals[:, :3], totals[:, 3:].mean(1, keepdim=True)), dim=1).numpy()
        del test
    return output
