"""E1351. Two-round opening credit on the verified, packed E859 rollout.

One pass over the typed turn clock. The same labels are computed and
checked in both arms. Only the selected Runner actor column can change.
No learner-visible features, simulation callbacks or reward bonuses.
"""
from hashlib import sha256
from unittest.mock import patch

from stock_gate import require


def labels(cache, enabled):
    import numpy as np
    import torch

    seqs = cache.sequences
    sizes = np.asarray([len(s.rows) for s in seqs], dtype='<i8')
    n = int(sizes.sum())
    require(type(enabled) is bool and len(sizes) > 0 and len(sizes) % 2 == 0 and (sizes > 0).all()
            and cache.states.shape == (n+1, 48) and cache.info.shape == (n, 6)
            and cache.targets.shape == (n, 4) and cache.targets.dtype == torch.float32
            and cache.states.dtype == torch.int16 and cache.info.dtype == torch.long
            and cache.states.device == cache.info.device == cache.targets.device
            and not cache.targets.requires_grad, 'Unexpected Outlook table')
    # Match plan_features.main_menu without importing analysis code on the worker.
    state = cache.states[:n]
    main = ((cache.info[:, 3] > 1) & (state[:, 0] == 1) & (state[:, 1] == 1)
            & (state[:, 3] == 2) & (state[:, 4] == 0) & (state[:, 14] > 0) & (state[:, 24] == 0))
    clock = torch.where(main, state[:, 2], -1).cpu().numpy()
    starts = np.r_[0, sizes.cumsum()]
    events = np.flatnonzero(clock >= 0)
    owner = np.searchsorted(starts, events, side='right')-1
    turns = clock[events].astype('<i8')
    require((owner % 2 == 1).all() and ((owner[1:] != owner[:-1]) | (turns[1:] >= turns[:-1])).all()
            and all(s.result in (-1, 1) and len(s.behavior) == sizes[i] and s.rows[0][4] == i % 2
                    for i, s in enumerate(seqs)), 'Wrong seat or round chronology')
    # Int16 rounds and +2 room make each seat its own disjoint search range.
    codes = owner*65536+turns
    first = np.flatnonzero(np.diff(codes, prepend=-1))
    roots, seats = events[first], owner[first]
    future = np.searchsorted(codes[first], codes[first]+2)
    more = np.append(seats, -1)[future] == seats
    values = np.asarray([seqs[i].behavior[k-starts[i]][1] for i, k in zip(seats, roots, strict=True)],
                        dtype=np.float64)
    require((np.abs(values) <= 1).all(), 'Invalid Runner forecast')
    after = np.asarray([seqs[i].result for i in seats], dtype=np.float64)
    after[more] = values[future[more]]
    labels = (after-values).astype('<f4')

    # Compare the original column to the source before any mutation. Keep a
    # private CPU copy even in the CPU rehearsal, where .cpu() can alias.
    old = cache.targets[:, 3].cpu().numpy().copy()
    require(np.isfinite(old).all() and np.array_equal(old, np.concatenate([s.advantages for s in seqs])),
            'Stale or repeated actor assignment')
    blend = old.copy()
    blend[roots] = .75*old[roots]+.25*labels
    h = sha256(sizes.tobytes())
    h.update(np.column_stack((roots, turns[first], np.where(more, np.append(roots, -1)[future], -1)))
             .astype('<i8').tobytes())
    h.update(labels.tobytes())

    def checksum(data):
        digest = h.copy()
        digest.update(data.tobytes())
        return digest.hexdigest()

    desired = blend if enabled else old
    cache.targets[:, 3].copy_(torch.from_numpy(desired))
    actual = cache.targets[:, 3].cpu().numpy()
    require(np.array_equal(actual, desired), 'Wrong packed actor labels')
    return dict(games=len(seqs)//2, roots=len(roots), terminals=int(np.count_nonzero(~more)),
                changed=int(np.count_nonzero(actual != old)), live_sha256=checksum(old),
                blend_sha256=checksum(blend), applied_sha256=checksum(actual))


class Passes:
    """Inspect real minibatch order without changing the original shuffler or CUDA graphs."""
    def __init__(self, ordered, cache, proof):
        self.ordered, self.cache, self.proof = ordered, cache, proof
        self.targets = cache.targets
        self.version = cache.targets._version

    def run(self, epoch, net, opt, sequences, args, rng, *, rl, resident, **options):
        import numpy as np
        plan = self.ordered.plan
        require(rl is True and resident is self.cache is plan.layout.cache and resident.sequences is sequences
                and resident.targets is self.targets and self.targets._version == self.version
                and len(self.proof['passes']) < 2, 'Changed Outlook batch')
        order = []
        update = plan.update

        def submit(model, optimizer, blocks, *a, **kw):
            require(model is net and optimizer is opt, 'Different Outlook learner')
            order.extend(resident.index[id(seq), k] for seq, k in blocks)
            return update(model, optimizer, blocks, *a, **kw)

        with patch.object(plan, 'update', submit):
            result = self.ordered.run(epoch, net, opt, sequences, args, rng, rl=rl, resident=resident, **options)
        require(sorted(order) == list(range(self.proof['blocks'])) and resident.targets is self.targets
                and self.targets._version == self.version, 'Repeated or missing Outlook targets')
        self.proof['passes'].append(sha256(np.asarray(order, dtype='<i8').tobytes()).hexdigest())
        return result

    def finish(self):
        require(len(self.proof['passes']) == 2, 'Missing Outlook pass')
        return self.ordered.finish()
