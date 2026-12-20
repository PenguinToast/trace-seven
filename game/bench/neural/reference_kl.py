"""E848. A direct PPO penalty to each seat's own recent policy.

Adapted from https://arxiv.org/pdf/2510.18183, Algorithm 4. Only the
per-menu distribution is differentiated. The sampled histories, reference,
ordinary advantages and value targets are fixed during both PPO passes.
"""
from hashlib import sha256
from time import perf_counter

import numpy as np
import torch

from anchor_learner import Anchor, chronological
from dual_report import require
from paired_actor import SEATS


PERIOD = 8
COEFFICIENT = .03


def fingerprint(state):
    h = sha256()
    for name in sorted(state):
        x = state[name].detach().contiguous().cpu()
        h.update(str((name, x.shape, x.dtype)).encode())
        h.update(x.reshape(-1).view(torch.uint8).numpy())
    return h.hexdigest()


class Reference(Anchor):
    """Keep one snapshot per eight consecutive independently accepted rotations."""

    def __init__(self, net, initial, start=0, saved=None):
        super().__init__(net, initial)
        self.next = start
        if start % PERIOD:
            require(saved is not None and saved['start'] == start-start % PERIOD
                    and saved['period'] == PERIOD and saved['coefficient'] == COEFFICIENT
                    and saved['weights'].keys() == self.weights.keys()
                    and fingerprint(saved['weights']) == saved['sha256'], 'Wrong reference boundary')
            for name, x in self.weights.items():
                src = saved['weights'][name]
                require(src.shape == x.shape and src.dtype == x.dtype, 'Changed reference model')
                x.copy_(src)
        else:
            require(saved is None, 'Unexpected reference across reset')
        self.sha = fingerprint(self.weights)

    def snapshot(self):
        # A block boundary already has the next reference in the learner.
        # Otherwise keep the rolling reference in the authenticated save.
        if self.next % PERIOD:
            return dict(start=self.next-self.next % PERIOD, period=PERIOD, coefficient=COEFFICIENT,
                        sha256=self.sha, weights=self.weights)

    def apply(self, sequences, trajectories, sim, iteration, decisions, graphs):
        require(iteration == self.next, 'Skipped or repeated reference step')
        if iteration and iteration % PERIOD == 0:
            for k, x in self.net.state_dict().items():
                self.weights[k].copy_(x)
            self.sha = fingerprint(self.weights)
        receipt = super().apply(sequences, trajectories, sim, iteration, decisions, graphs)
        self.next += 1
        return receipt

    def _apply(self, sequences, trajectories, sim, iteration, decisions):
        start = perf_counter()
        games = chronological(sequences, trajectories, sim)
        require(len(games) == 432, 'Wrong reference batch')
        reset = iteration % PERIOD == 0
        proof = sha256()
        stats = {s: dict(choices=0, kl=0.) for s in SEATS}
        menus = [[] for _ in sequences]
        for chunk, prior, kl, _ in self.comparisons(games, proof, reset):
            for t, (j, _, row, menu) in enumerate(chunk):
                side = int(row[4])
                index = 2*j + side
                require(sequences[index].rows[len(menus[index])] is row, 'Changed reference chronology')
                menus[index].append(prior[t, :len(menu)].copy())
                if len(menu) > 1:
                    item = stats[SEATS[side]]
                    item['choices'] += 1
                    item['kl'] += float(kl[t])
        for seq, parts in zip(sequences, menus, strict=True):
            require(len(parts) == len(seq.rows) > 0, 'Incomplete reference history')
            seq.reference_logp = np.concatenate(parts)
        require(sum(s['choices'] for s in stats.values()) == decisions, 'Missing reference choices')
        return dict(parent=self.parent, period=PERIOD, coefficient=COEFFICIENT, reset=reset,
                    start=iteration-iteration % PERIOD, weights_sha256=self.sha, rows=sum(map(len, games)),
                    reference_sha256=proof.hexdigest(), seconds=perf_counter()-start, **stats)


def stage(host, sequences):
    """Align every reference with a resident action, reserving address zero."""
    require(host.device.type == 'cpu' and not hasattr(host, 'reference_logp'), 'Expected fresh host resident')
    meta = host.info.numpy()
    flat = np.empty(len(host.actions), np.float32)
    flat[0] = 0.
    pos, offset = 0, 1
    for seq in sequences:
        width = np.fromiter((r[1] for r in seq.rows), dtype=np.int64)
        n = len(width)
        values = seq.reference_logp
        require(n and values.shape == (int(width.sum()),) and values.dtype == np.float32
                and np.isfinite(values).all() and (values <= 0).all()
                and np.array_equal(meta[pos:pos+n, 3], width)
                and np.array_equal(meta[pos:pos+n, 2], offset+np.cumsum(width)-width)
                and host.rows[host.index[id(seq), 0], 0].item() == pos, 'Misaligned reference choices')
        flat[offset:offset+len(values)] = values
        pos += n
        offset += len(values)
    require(pos == len(meta) and offset == len(flat), 'Incomplete reference table')
    host.reference_logp = torch.from_numpy(flat)


def gather(batch, width):
    """Read live GPU IDs on every replay, including repeated short-tail slots."""
    cache = batch.cache
    rows = cache.rows.index_select(0, batch.ids).flatten()
    valid = cache.valid.index_select(0, batch.ids).reshape(-1, 1)
    offset, count = cache.info.index_select(0, rows)[:, 2:4].unbind(1)
    col = cache.apos[:width]
    address = (offset[:, None] + col) * ((col < count[:, None]) & valid)
    return cache.reference_logp.index_select(0, address.flatten()).view(-1, width)


def divergence(logp, fixed, active):
    """Sum KL(current || reference) over voluntary rows, with finite padding."""
    require(logp.shape == fixed.shape and not fixed.requires_grad, 'Wrong reference distribution')
    # Replace the padded -inf before multiplying by zero to keep backward finite.
    log_ratio = logp.masked_fill(logp.isneginf(), 0.) - fixed
    return ((logp.exp() * log_ratio).sum(1) * active).sum()
