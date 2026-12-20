"""Bound capture streams in one single-threaded Scratch benchmark process.

Only the actor and PPO capture sites see this facade. Keep their original
waits, graph-private storage and current-stream replay order. Never alter
torch.cuda globally or clear workspaces that a live graph could reference.
"""
from contextlib import contextmanager
import threading
from unittest.mock import patch

import torch

import inference
import ppo_graph
from stream_fixture import require


class _View:
    def __init__(self, base, **overrides):
        self._base = base
        self.__dict__.update(overrides)

    def __getattr__(self, key):
        return getattr(self._base, key)


@contextmanager
def streams(reuse=True):
    """Count requests and actual streams by role on one visible CUDA device."""
    require(torch.cuda.device_count() == 1 and inference.torch is ppo_graph.torch is torch,
            'Use a fresh single-device worker')
    owner = threading.get_ident()
    stats = {role: [] for role in ('actor', 'ppo')}

    def view(role):
        saved = None

        def request(device=None):
            nonlocal saved
            require(threading.get_ident() == owner, 'Concurrent capture is unsupported')
            current = torch.cuda.current_stream(device)
            if saved is None or not reuse:
                saved = torch.cuda.Stream(device=device)
            require(current.device == saved.device and current != saved, 'Invalid capture stream')
            stats[role].append(saved.cuda_stream)
            return saved

        return _View(torch, cuda=_View(torch.cuda, Stream=request))

    with patch.object(inference, 'torch', view('actor')), patch.object(ppo_graph, 'torch', view('ppo')):
        yield stats
    torch.cuda.synchronize()
    if reuse:
        require(all(len(set(ids)) <= 1 for ids in stats.values())
                and not set(stats['actor']).intersection(stats['ppo']), 'Unexpected sharing')
