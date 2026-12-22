"""E1412. Release oversized idle rollout graphs before a very wide dynamic menu.

The caller is the exclusive actor at a decision boundary. No change to
batch shape, action mask, model, dtype, or the order of floating operations.
"""
import torch

import inference
from wide_actions import LIMIT


def release(graphs, rows, board, actions):
    """Drop only buffers larger than the 384 primary slots. Never catch an OOM."""
    if (not graphs.compact or graphs.lean or rows*actions <= LIMIT
            or inference.bucket(rows, board, actions, compact=True) is not None):
        return ()
    keys = tuple(sorted(k for k in graphs.entries if k[0] > 384))
    if keys:
        torch.cuda.synchronize(graphs.net.device)
        for key in keys:
            del graphs.entries[key]
        torch.cuda.empty_cache()
    return keys


class RolloutGraphs(inference.RolloutGraphs):
    def __call__(self, state, board, actions, hidden):
        release(self, len(state), board.size(1), actions.size(1))
        return super().__call__(state, board, actions, hidden)
