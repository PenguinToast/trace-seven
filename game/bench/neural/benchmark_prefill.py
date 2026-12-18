"""Deterministic allocation controls only for isolated benchmark processes."""
from contextlib import contextmanager

import torch


@contextmanager
def prefill(enabled):
    """Disposable, single-process benchmark only. Never relax algorithm selection.

    Only the known-value prefill of uninitialized allocations changes. Keep this
    process-global switch confined to the measured phase.
    """
    if enabled is None:
        yield
        return
    settings = torch.utils.deterministic
    original = settings.fill_uninitialized_memory
    if not original or not torch.are_deterministic_algorithms_enabled() or torch.is_deterministic_algorithms_warn_only_enabled():
        raise RuntimeError('Require strict deterministic algorithms and stock memory prefill')
    try:
        settings.fill_uninitialized_memory = enabled
        if settings.fill_uninitialized_memory is not enabled:
            raise RuntimeError('Unable to configure benchmark memory prefill')
        yield
    finally:
        settings.fill_uninitialized_memory = original
