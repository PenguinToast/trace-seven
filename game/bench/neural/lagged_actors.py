"""Split a packed two-seat rollout without changing the simulator's net/net jobs.

The controller supplies an independent frozen snapshot, including a current
clone in the control arm. Roles are local to this call (remap on recovery).
The arena samples and records BOTH seats. Exclude the frozen seats in the
learner, never in the transcript, referee or recovery paths.
"""
from contextlib import contextmanager
from threading import get_ident
from time import perf_counter

import torch

import native_forward
from model import state_width
from native_forward import Forward


def _check_roles(roles):
    if type(roles) is not tuple or not roles or any(
            r is not None and (type(r) is not str or r not in ('corp', 'runner')) for r in roles):
        raise ValueError('Expected a tuple of opponent seats or None in local game order')


class LaggedForward:
    """Forward.step adapter for one packed, non-pipelined arena.play.

    As with Forward, read back the scores before stepping again. The inverse
    permutation and both policies' input buffers are reused asynchronously.
    """

    def __init__(self, model, graphs, games, *, rival, rival_graph, roles, optimized=True):
        _check_roles(roles)
        if not optimized or type(games) is not int or games != len(roles):
            raise ValueError('Expected packed inference and one role per local game')
        if (rival is model or rival.training or any(p.requires_grad for p in rival.parameters())
                or not model.spec.get('profile') or model.spec != rival.spec or model.config != rival.config
                or state_width(model) != state_width(rival) or model.device != rival.device):
            raise ValueError('Expected a separate frozen opponent with matching policy and state width')
        live = {p.untyped_storage().data_ptr() for p in model.parameters()}
        if any(p.untyped_storage().data_ptr() in live for p in rival.parameters()):
            raise ValueError('Opponent shares parameter storage with the learner')
        if ((graphs is None) != (rival_graph is None) or graphs is not None and (
                graphs.net is not model or rival_graph.net is not rival or graphs.bf16 != rival_graph.bf16
                or graphs.compact != rival_graph.compact or graphs.lean != rival_graph.lean)):
            raise ValueError('Expected separate matching rollout graphs')
        self.roles = roles
        self._live = Forward(model, graphs, games, optimized=True)
        self._old = Forward(rival, rival_graph, games, optimized=True)
        self._inverse = torch.empty(2 * games, dtype=torch.long, pin_memory=model.device.type == 'cuda')
        self._index_bytes = 0

    @property
    def upload_bytes(self):
        return self._live.upload_bytes + self._old.upload_bytes + self._index_bytes

    @torch.inference_mode()
    def step(self, batch, *, bf16):
        if not batch or self._live.graphs is not None and self._live.graphs.bf16 != bf16:
            raise ValueError('Expected a nonempty frame with matching graph precision')
        live, old, old_slots, seen = [], [], [], set()
        inverse = [0] * len(batch)
        for slot, item in enumerate(batch):
            i, side = item['i'], item['side']
            if (type(i) is not int or not 0 <= i < len(self.roles) or side not in ('corp', 'runner')
                    or item.get('pilot', 'net') != 'net' or (i, side) in seen):
                raise ValueError('Invalid or duplicate local game seat')
            seen.add((i, side))
            if self.roles[i] == side:
                old_slots.append(slot)
                old.append(item)
            else:
                inverse[slot] = len(live)
                live.append(item)
        if not old:
            return self._live.step(live, bf16=bf16)
        if not live:
            return self._old.step(old, bf16=bf16)

        # Join in live, rival order and undo that permutation on device.
        for index, slot in enumerate(old_slots, len(live)):
            inverse[slot] = index
        host = self._inverse[:len(batch)]
        host.numpy()[:] = inverse
        order = host.to(self._live.model.device, non_blocking=True)
        self._index_bytes += host.numel() * host.element_size()
        live_logits, live_values, live_hidden, ready = self._live.step(live, bf16=bf16)
        # The arena uses this boundary for accounting. Keep dispatch of
        # the first forward out of the second partition's packing time.
        submit = perf_counter() - ready
        old_logits, old_values, old_hidden, ready = self._old.step(old, bf16=bf16)
        width = max(live_logits.size(1), old_logits.size(1))

        def bundle(logits, values, hidden):
            # Padded moves must contribute exactly zero sampling mass.
            if logits.size(1) < width:
                logits = torch.nn.functional.pad(logits, (0, width - logits.size(1)), value=-torch.inf)
            return torch.cat((logits, values[:, None], hidden), 1)

        output = torch.cat((bundle(live_logits, live_values, live_hidden),
                            bundle(old_logits, old_values, old_hidden))).index_select(0, order)
        return output[:, :width], output[:, width], output[:, width+1:], ready - submit


@contextmanager
def use_opponent(rival, rival_graph, roles):
    """Install for exactly one packed play in an isolated training process."""
    _check_roles(roles)
    owner = get_ident()
    used = False

    def create(model, graphs, games, *, optimized=False):
        nonlocal used
        if used or get_ident() != owner:
            raise RuntimeError('Expected one non-pipelined arena.play in the owning thread')
        used = True
        return LaggedForward(model, graphs, games, rival=rival, rival_graph=rival_graph,
                             roles=roles, optimized=optimized)

    # E367 arena.play imports this symbol locally at the start of each
    # packed play. A retry gets a fresh scope and new private histories.
    if native_forward.Forward is not Forward:
        raise RuntimeError('Native forward already overridden')
    native_forward.Forward = create
    try:
        yield
        if not used:
            raise RuntimeError('Expected a packed arena.play')
    finally:
        native_forward.Forward = Forward
