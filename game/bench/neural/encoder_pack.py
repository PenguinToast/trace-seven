"""E627. Share piece and move encodings within one seat's 16-step PPO block.

The raw board and menu tables are immutable for the entire two-pass update.
Keep only addresses across optimizer steps. Recompute embeddings, messages,
both cross reads and every downstream gradient with current parameters.
"""
import ctypes as ct
from pathlib import Path

import numpy as np
import torch
from torch.nn import functional as F

from stream_fixture import require
from union_reads import attend


def build(board, actions, info, indices, library):
    """Run the v1 encoder planner on the CPU tables of an ordinary Resident."""
    for x, width, dtype in ((board, 32, np.int16), (actions, 36, np.int16),
                            (info, 6, np.int64), (indices, 16, np.int64)):
        require(isinstance(x, np.ndarray) and x.ndim == 2 and x.shape[1] == width
                and x.dtype == dtype and x.flags.c_contiguous and x.flags.aligned
                and 0 < len(x) < 2**30, 'Bad Resident table')
    require(len(indices) <= len(info) <= indices.size and indices.min() >= 0
            and indices.max() < len(info), 'Invalid seat history')
    pieces = np.zeros((len(board), 2), np.int32)
    options = np.zeros((len(actions), 4), np.int32)
    edges = np.zeros((2*len(board), 3), np.int32)
    prior = np.zeros(len(info), np.int32)
    back = np.zeros(len(actions), np.int32)
    offsets = np.zeros((len(indices)+1, 3), np.int32)
    run = ct.CDLL(str(Path(library).resolve(strict=True))).trace7_encoder_pack_v1
    flags = ('C_CONTIGUOUS', 'ALIGNED')
    row = np.ctypeslib.ndpointer(np.int16, ndim=2, flags=flags)
    meta = np.ctypeslib.ndpointer(np.int64, ndim=2, flags=flags)
    out = np.ctypeslib.ndpointer(np.int32, flags=(*flags, 'WRITEABLE'))
    run.argtypes = [row, ct.c_size_t, row, ct.c_size_t, meta, ct.c_size_t, meta, ct.c_size_t] + [out]*6
    run.restype = ct.c_int64
    result = run(board, len(board), actions, len(actions), info, len(info), indices, len(indices),
                 pieces, options, edges, prior, back, offsets)
    p, a, e = offsets[-1]
    require(result == 1 and not offsets[0].any() and 0 < p < len(board) and 0 < a < len(actions)
            and 0 <= e < len(edges) and (np.diff(offsets, axis=0) >= [1, 1, 0]).all()
            and not back[0] and back[1:].min() > 0, 'Invalid encoder layout or nonlocal input')
    return pieces[:p], options[:a], edges[:e], prior, back, offsets


class Layout:
    def __init__(self, host, cache, library):
        require(host.device.type == 'cpu' and host.length == cache.length == 16
                and host.index == cache.index and host.labels is None and cache.labels is None
                and not cache.share_board and not cache.bound_links and cache._counts is None
                and not getattr(cache, 'shared_registration', 0), 'Expected matching dense PPO data')
        p, a, e, prior, back, offsets = build(host.board.numpy(), host.actions.numpy(),
                                            host.info.numpy(), host.rows.numpy(), library)
        self.cache = cache
        self.widths = np.diff(offsets, axis=0)
        self.counts = offsets[-1].tolist()
        device = cache.device
        # Pad using a single dummy row in each table, including entirely
        # unlinked groups. Keep all row IDs local to their original group.
        def upload(x):
            return torch.from_numpy(x).to(device)
        self.tables = [upload(np.vstack([np.zeros((1, t.shape[1]), np.int32), t])) for t in (p, a, e)]
        self.prior, self.back = upload(prior[host.rows.numpy()]), upload(back)
        self.starts = upload(offsets[:-1]).long()
        self.width = upload(self.widths)
        self.columns = torch.arange(max(1, int(self.widths.max())), device=device)
        self.bits = 1 << torch.arange(16, device=device, dtype=torch.int32)

    def gather(self, blocks, action_width, *, indices=None):
        cache = self.cache
        ids = [cache.index[id(s), start] for s, start in blocks]
        widths = self.widths[ids].max(axis=0)
        ix = torch.as_tensor(ids, device=cache.device) if indices is None else indices
        return self.select(ix, action_width, widths)

    def select(self, ix, action_width, widths):
        cache = self.cache
        g = len(ix)
        first, counts = self.starts[ix], self.width[ix]
        def table(i):
            cols = self.columns[:max(1, int(widths[i]))]
            address = (first[:, i:i+1] + 1 + cols) * (cols < counts[:, i:i+1])
            return self.tables[i][address]
        p, a, edges = (table(i) for i in range(3))
        pieces, options = cache.board[p[..., 0]].int(), cache.actions[a[..., 0]].int()
        visible = torch.cat((p[..., 1], a[..., 1]), 1)
        mask = (visible[:, None, :] & self.bits[:, None]) != 0
        rows = cache.rows.index_select(0, ix)
        meta = cache.info[rows]
        cols = cache.apos[:action_width]
        back = self.back[(meta[..., 2:3] + cols) * (cols < meta[..., 3:4])]
        return pieces, options, a[..., 2:], edges, self.prior[ix], back.view(g, -1), mask


def lookup(values, index):
    """The first slot is an explicit zero, even when the hidden design is trainable."""
    width = values.size(-1)
    return F.pad(values, (0, 0, 1, 0)).gather(1, index.long().unsqueeze(-1).expand(-1, -1, width))


def members(net, pieces, edges):
    messages = net.send(pieces)
    sources = lookup(messages, edges[..., 1])
    destinations = edges[..., 2:3].long().expand_as(sources)
    inbox = messages.new_zeros(len(messages), messages.size(1)+1, messages.size(2))
    for channel in (0, 1):
        inbox.scatter_add_(1, destinations, sources * (edges[..., :1] == channel))
    return net.local_norm(pieces + net.receive(inbox[:, 1:]))


def critic_input(context, side, shares):
    """Scale only the value gradient into the shared context, before clipping."""
    corp, runner = shares
    if corp == runner == 1.:
        return context
    if corp == runner:
        scale = corp
    else:
        # State column zero is 0 for Corp and 1 for Runner. Keep this
        # selection on device so replay can change the seats in any row.
        seat = side.to(context.dtype)
        scale = (1. - seat) * corp + seat * runner
    detached = context.detach()
    return detached + scale * (context - detached)


def forward(net, data, state, board, actions, hidden, selected, *, compute_belief=False,
            detach_belief=False, return_chosen=False, readout_layout=None, seat_critic=(1., 1.)):
    """Equivalent to Policy.forward for the compact E542 PPO objective only."""
    require(net.training and torch.is_grad_enabled() and net.linked and not net._pack_moves
            and net.spec['profile'] == 'manual-compact-9-pass' and tuple(net._board_reads) == (0, 2)
            and net.grouped_architecture() and not compute_belief
            and not detach_belief and not return_chosen and readout_layout is None,
            'Expected ordinary compact PPO without beliefs')
    p, a, links, edges, prior, back, mask = data
    g, steps, slots = mask.shape
    n, w = len(state), net.width
    require(steps == 16 and n == g*steps == len(board) == len(actions) == len(selected)
            and len(hidden) == g and slots == p.size(1)+a.size(1) and back.numel() == actions.size(1)*n,
            'Misaligned encoder layout')
    cards = net.design.weight + net.text(net.prints)*8.
    fields = torch.cat((p[..., 2:20], p[..., 22:]), -1)
    base = net.input_norm(cards[p[..., 0]] + net.zone(p[..., 1]) + net.piece(fields.float().asinh()))
    pieces = members(net, base, edges)
    # Packed pointers already resolve the first matching representation.
    # Identical extra copies remain separate slots in the attention mask.
    src, dst, last = lookup(pieces, torch.cat((links[..., 0], links[..., 1], prior), 1)).split(
        (a.size(1), a.size(1), steps), 1)
    moves = cards[a[..., 0]] + net.kind(a[..., 1]) + net.option(a[..., 4:].float().asinh())
    moves = moves + net.source(src) + net.target(dst)
    source = torch.cat((pieces, net.input_norm(moves)), 1)
    chosen = lookup(p[..., 3:4], prior).view(n).long()
    timing = net.phase(state[:, 3]) + net.phase(state[:, 4] + 32) + net.phase(state[:, 24] + 64)
    z = net.queries + net.state(state.float().asinh())[:, None]
    z = z + .4*timing[:, None] + net.prior(last.reshape(n, 1, w) + net.kind(chosen)[:, None])
    allowed = mask.repeat_interleave(len(net.queries), dim=1).unsqueeze(1)
    for i, block in enumerate(net.blocks):
        if i in net._board_reads:
            z = z + attend(z, source, allowed, mask, block)
            z = z + block.ff(z)
        else:
            z = block(z)
    # From here each step again has its own complete menu in wire order.
    current = z.mean(1)
    past, final = net.history(current.view(g, steps, w), hidden.unsqueeze(0))
    context = net.context(torch.cat((current, past.reshape(n, w)), 1))
    legal = actions[..., 1] != 0
    readout = net.readout(lookup(moves, back).view(n, -1, w) + context[:, None], z)
    side = state[:, :1].long()
    scores = net.policy(readout)
    logits = scores.gather(2, side[:, None].expand(-1, scores.size(1), -1)).squeeze(2).float()
    if net.interaction is not None:
        logits = logits + net.interaction(readout, context, side)
    value = net.value(critic_input(context, side, seat_critic)).gather(1, side).squeeze(1).float()
    choice = readout[torch.arange(n, device=state.device), selected]
    return logits.masked_fill(~legal, -torch.inf), value, None, final[0].float(), net.effects(choice).float()
