"""E695. Build disposable CPU tables while the TS referee finishes replay.

Wrap the original Resident factory before the worker installs its learner
gate. Keep a provisional result beside the matching early credit only. A
repair discards both, and only the final, verified update may call stage().
"""
import resident
from encoder_live import Layout, Plan, upload
from stream_fixture import require


class Stager:
    def __init__(self, factory, *, enabled=None):
        self.factory = factory
        self.enabled = enabled if enabled is not None else lambda index: True

    def prepare(self, sequences, spec, library):
        """Use neither the learner gate nor the accelerator during replay."""
        require(library and spec.get('profile') == 'manual-compact-9-pass',
                'Expected the checked shared encoder')
        try:
            host = self.factory(sequences, spec, 16, 'cpu', beliefs=False)
            layout = Layout(host, host, library)
        except (IndexError, ValueError, RuntimeError, MemoryError, OSError):
            # Never let invalid provisional rows skip independent replay.
            # If they survive, the ordinary post-audit path raises as usual.
            return None
        return _Provisional(self, layout, spec, library)

    def __call__(self, *args, _provisional=None, **kwargs):
        """The existing gated factory still handles every accepted update."""
        if _provisional is None:
            return self.factory(*args, **kwargs)
        require(not args and not kwargs and _provisional.owner is self
                and _provisional.layout is not None, 'Wrong provisional learner')
        return _provisional.layout.cache


class _Provisional:
    def __init__(self, owner, layout, spec, library):
        self.owner, self.layout, self.spec, self.library = owner, layout, spec, library
        self.seats = tuple((id(s), len(s.rows)) for s in layout.cache.sequences)

    def stage(self, sequences, spec, device, args, library):
        layout = self.layout
        try:
            require(layout is not None and sequences is layout.cache.sequences
                    and self.seats == tuple((id(s), len(s.rows)) for s in sequences)
                    and spec is self.spec and library == self.library and args.length == 16
                    and not args.pack_readout, 'Changed or consumed provisional rollout')
            # Resolve the worker's *current* Resident. This crosses the normal
            # verified / learning barrier before even the first upload.
            host = resident.Resident(_provisional=self)
            require(host is layout.cache, 'Wrong provisional host')
        finally:
            self.layout = None

        cache = layout.cache = upload(host, device)
        # Layout already padded the three tables and computed the per-block
        # indices on CPU. Retain the ordinary ragged widths on the host.
        layout.tables = [t.to(cache.device) for t in layout.tables]
        for name in ('prior', 'back', 'starts', 'width', 'columns', 'bits'):
            setattr(layout, name, getattr(layout, name).to(cache.device))
        return cache, Plan(layout, args, cache.device.type == 'cuda')
