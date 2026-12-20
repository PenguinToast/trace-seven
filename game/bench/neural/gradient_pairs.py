"""E670. Accumulate two full recurrent batches at fixed weights before clipping."""
import torch

from paired_exposure import starts
from stream_fixture import require


class GradientPairs:
    def __init__(self, params, sizes):
        self.params = tuple(params)
        self.sizes = tuple(sizes)
        self.pairs = starts(self.sizes)
        self.pending = False
        self.storage = self.mask = None
        self.seen = self.steps = 0

    @torch.no_grad()
    def ready(self, index):
        """Graph replay and eager backward both overwrite parameter gradients.

        Save an independent copy on first use and reuse its storage thereafter.
        The update is the arithmetic mean of the two ordinary PPO objectives,
        including their original per-chunk denominators and all loss terms.
        """
        require(index == self.seen < len(self.sizes), 'Changed gradient order')
        self.seen += 1
        if self.pending or index in self.pairs:
            mask = tuple(p.grad is not None for p in self.params)
            grads = [p.grad for p in self.params if p.grad is not None]
            require(grads and (self.mask is None or mask == self.mask), 'Changed gradient participation')
            if not self.pending:
                if self.storage is None:
                    self.mask = mask
                    self.storage = [g.clone() for g in grads]
                else:
                    torch._foreach_copy_(self.storage, grads)
                self.pending = True
                return False
            require(index-1 in self.pairs, 'Missing paired gradient')
            torch._foreach_lerp_(grads, self.storage, .5)
            self.pending = False
        self.steps += 1
        return True

    def receipt(self):
        require(not self.pending and self.seen == len(self.sizes)
                and self.steps == self.seen-len(self.pairs), 'Incomplete gradient accumulation')
        return dict(pairs=len(self.pairs), singles=self.seen-2*len(self.pairs),
                    optimizer_steps=self.steps, partial=sum(s < 64 for s in self.sizes))
