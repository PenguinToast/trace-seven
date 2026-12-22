"""E1342. Replace only selected PPO actor terms in an isolated 16-step learner.

Stage once per audited rollout. Both passes share the same fixed targets.
The host path uses ordinary (sequence, offset) blocks. The grouped learner
reads encoder_graph.Batch IDs again on every CUDA graph replay.
"""
from dataclasses import dataclass

import torch

from checkpoint_window import require
from circuit_gate import _adapt
import fork_surrogate as fork
import learning
from span_window import _bind


LENGTH = 16


@dataclass(frozen=True)
class Staged:
    sequences: tuple
    offsets: dict
    rows: torch.Tensor
    single_only: bool = False

    def host(self, blocks):
        """Follow _host_batch order, leaving the short tail inactive."""
        result = self.rows.new_zeros((len(blocks), LENGTH, 7))
        for out, (seq, start) in zip(result, blocks, strict=True):
            require(id(seq) in self.offsets and 0 <= start < len(seq.rows) and start % LENGTH == 0,
                    'Wrong fork history or block')
            pos = self.offsets[id(seq)]+start
            n = min(LENGTH, len(seq.rows)-start)
            out[:n] = self.rows[pos:pos+n]
        return result.flatten(0, 1)

    def gather(self, batch):
        """Padding can repeat a selected row. Mask it even before the PPO loss."""
        cache, ids = batch.cache, batch.ids
        require(cache.length == LENGTH and len(cache.sequences) == len(self.sequences)
                and all(a is b for a, b in zip(cache.sequences, self.sequences, strict=True))
                and len(cache.targets) == len(self.rows) and ids.device == self.rows.device,
                'Wrong rollout for paired PPO')
        rows = cache.rows.index_select(0, ids).flatten()
        valid = cache.valid.index_select(0, ids).reshape(-1, 1)
        return self.rows.index_select(0, rows)*valid


def stage(sequences, selected, device='cpu', *, single_only=False):
    """selected contains (live seat sequence, seat row, Fork, verified extra value)."""
    sequences = tuple(sequences)
    offsets, size = {}, 0
    for seq in sequences:
        n = len(seq.rows)
        require(id(seq) not in offsets and n and seq.result in (-1, 1)
                and seq.behavior is not None and len(seq.behavior) == n
                and all(x is not None and x.shape == (n,) for x in (seq.returns, seq.advantages)),
                'Expected distinct credited live histories')
        offsets[id(seq)] = size
        size += n
    require(size > 0, 'Empty live rollout')
    entries = [None]*size
    for seq, root, pair, extra in selected:
        require(id(seq) in offsets and type(root) is int and 0 <= root < len(seq.rows),
                'Unknown opening')
        pos = offsets[id(seq)]+root
        row = seq.rows[root]
        old, before = seq.behavior[root][:2]
        require(entries[pos] is None and isinstance(pair, fork.Fork) and len(pair.old) == 2
                and 0 <= pair.live < row[1] and 0 <= pair.extra < row[1] and pair.live == row[2]
                and pair.old[0] == old, 'Duplicate or inconsistent opening')
        entries[pos] = pair, before, fork.target(seq, root), extra
    return Staged(sequences, offsets, fork.table(entries, single_only=single_only).to(device), single_only)


def make_update(data, mode):
    """Return learning.update with a rollout-local actor objective and unchanged optimizer."""
    require(isinstance(data, Staged) and mode in ('ordinary', 'single', 'paired'), 'Unknown fork objective')
    require(not data.single_only or mode == 'single', 'Expected single-action control')
    if mode == 'ordinary':
        return learning.update

    def fork_terms(logp, ratio, ordinary, resident, blocks, length):
        require(length == LENGTH, 'Expected 16-step PPO')
        targets = data.host(blocks) if resident is None else data.gather(resident)
        if mode == 'paired':
            return fork.surrogate(logp, ordinary, targets)
        # Use the live action alone with exactly the same two-round horizon.
        advantage = targets[:, 5]
        single = torch.minimum(ratio*advantage, ratio.clamp(.8, 1.2)*advantage)
        return torch.where(targets[:, 0] > 0, single, ordinary)

    line = 'surrogate = torch.minimum(ratio * advantage, ratio.clamp(.8, 1.2) * advantage)'
    adapted = _adapt(learning.update, line, line+'\n            surrogate = fork_terms('
                     'logp, ratio, surrogate, resident, blocks, length)')
    return _bind(adapted, fork_terms=fork_terms)
