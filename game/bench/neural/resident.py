"""Store a frozen PPO rollout once, gather padded recurrent blocks on device.

The board and action tables are ragged. Row 0 in each is reserved for
padding. Target labels are a separate buffer, never a policy input.
"""
import numpy as np
import torch

from model import STATE


def registration_width(board, info, sequences):
    """Prove a common length of static, unlinked starting-list rows.

    Check the CPU table actually uploaded to the learner. Only zones 1 and 2
    qualify. Every other piece and every move stays in its original position.
    """
    starts = np.cumsum([0] + [len(s.rows) for s in sequences])
    first, count = info[:, :2].T
    lengths = []
    for i in starts[:-1]:
        zone = board[first[i]:first[i]+count[i], 1]
        live, = np.nonzero((zone != 1) & (zone != 2))
        if not len(live) or not live[0]:
            raise ValueError('Missing registration or live board')
        lengths.append(live[0])
    width = int(min(lengths))
    if count.min() <= width:
        raise ValueError('Truncated registration')
    links = board[:, 20:22]
    if np.any((links > 0) & (links <= width)):
        raise ValueError('Registration receives a board message')
    # Sliding views keep scratch space bounded by one seat history. The
    # first observation itself is also checked for outbound links.
    prefixes = np.lib.stride_tricks.sliding_window_view(board, width, axis=0)
    for start, end in zip(starts[:-1], starts[1:]):
        expected = prefixes[first[start]]
        if expected[20:22].any() or np.any(prefixes[first[start:end]] != expected):
            raise ValueError('Linked or changing registration')
    return width


def link_ranges(board, info, indices):
    """Half-open source intervals for each recurrent block, first hosts then servers.

    All bounds come from the CPU rows before upload. Empty observations cannot
    widen the range, and the block index includes repeated partial-tail rows.
    """
    first, count = info[:, :2].T
    ranges = []
    for field in (20, 21):
        sources = np.flatnonzero(board[:, field])
        row = np.searchsorted(first, sources, side='right') - 1
        targets = board[sources, field]
        if (row < 0).any() or (targets < 1).any() or (targets > count[row]).any():
            raise ValueError('Link destination outside its observation')
        slot = sources - first[row]
        lo = np.full(len(info), len(board), dtype=np.int64)
        hi = np.zeros(len(info), dtype=np.int64)
        np.minimum.at(lo, row, slot)
        np.maximum.at(hi, row, slot + 1)
        ranges.append(np.stack((lo[indices].min(1), hi[indices].max(1)), axis=1))
    return np.stack(ranges, axis=1)


class Schedule:
    """One index transfer per frozen sequence of PPO batches, no change to shapes."""
    def __init__(self, cache, chunks):
        if (cache._counts is not None or getattr(cache, 'shared_registration', 0)
                or cache.share_board or cache.bound_links):
            raise ValueError('Preloaded batches require ordinary Resident layout')
        self.cache = cache
        self.chunks = tuple(tuple(c) for c in chunks)
        ids, sizes, self.shapes = [], [], []
        for chunk in self.chunks:
            batch = [cache.index[id(s), i] for s, i in chunk]
            if not batch:
                raise ValueError('Empty recurrent batch')
            b, a, _, _ = map(max, zip(*(cache.shapes[i] for i in batch)))
            self.shapes.append((b, a))
            sizes.append(len(batch))
            ids.extend(batch)
        self.ids = torch.as_tensor(ids, dtype=torch.long, device=cache.device).split(sizes)
        self.next = 0

    def gather(self, blocks, length, beliefs):
        i = self.next
        if (i >= len(self.chunks) or self.chunks[i] is not blocks
                or length != self.cache.length or beliefs):
            raise ValueError('Changed preloaded update order or supervision')
        self.next += 1
        return self.cache._gather(self.ids[i], *self.shapes[i], False)

    def readout_layout(self, blocks, width):
        return None


class Resident:
    def __init__(self, sequences, spec, length, device, *, beliefs=True, pack_readout=False,
                 share_registration=False, share_board=False, bound_links=False):
        if not sequences or length < 1 or len({id(s) for s in sequences}) != len(sequences):
            raise ValueError('Expected distinct seat trajectories and a positive block length')
        self.device, self.length = torch.device(device), length
        self.sequences = sequences
        self.index = {}
        self.shapes = []
        width_b, width_a = (spec['dimensions'][k] for k in ('board', 'actions'))
        self.share_board = share_board
        self.bound_links = bound_links
        if bound_links and (beliefs or pack_readout or share_registration or share_board
                            or spec['version'] != 2 or width_b != 32):
            raise ValueError('Bounded links require dense v2 PPO without beliefs or packing')
        self.board_rows_projected = 0
        if share_board and (beliefs or share_registration or spec['version'] != 2 or width_b != 32):
            raise ValueError('Board sharing requires version two without beliefs or registration sharing')
        size = sum(len(seq.rows) for seq in sequences)
        blocks = sum((len(s.rows)+length-1)//length for s in sequences)
        indices = np.empty((blocks, length), dtype=np.int64)
        info = np.empty((size, 6), dtype=np.int64)
        weighted = getattr(sequences[0], 'value_weights', None) is not None
        targets = np.empty((size, 5 if weighted else 4), dtype=np.float32)
        states = np.empty((size+1, STATE), dtype=np.int16)
        states[-1] = 0
        boards, actions, labels, hidden = [], [], [], []
        b_offset = a_offset = 1
        pos = 0
        for seq in sequences:
            n = len(seq.rows)
            if not n or seq.behavior is None or len(seq.behavior) != n or seq.returns is None or seq.advantages is None:
                raise ValueError('Compute complete-game PPO credit before staging a rollout')
            for start in range(0, n, length):
                key = (id(seq), start)
                block = len(self.index)
                self.index[key] = block
                stop = min(n, start+length)
                indices[block] = np.minimum(np.arange(start, start+length), stop-1) + pos
                hidden.append(seq.behavior[start][2])
                max_b = max_a = 0
                labeled = False
                for j in range(start, stop):
                    row = seq.rows[j]
                    b, a, answer = map(int, row[:3])
                    m = 4 + STATE + b*width_b
                    if b < 1 or not 0 <= answer < a or len(row) != m + a*width_a + b:
                        raise ValueError('Incompatible PPO row or action index')
                    states[pos+j] = row[4:4+STATE]
                    boards.append(row[4+STATE:m])
                    actions.append(row[m:m+a*width_a])
                    if beliefs:
                        labels.append(row[-b:])
                        labeled = labeled or row[-b:].max() >= 0
                    # Following state crosses a block boundary but never a seat.
                    after = pos+j+1 if j+1 < n else size
                    info[pos+j] = (b_offset, b, a_offset, a, answer, after)
                    b_offset += b
                    a_offset += a
                    max_b, max_a = max(max_b, b), max(max_a, a)
                self.shapes.append((max_b, max_a, labeled, stop-start))
            dst = targets[pos:pos+n]
            dst[:, 0], dst[:, 1] = seq.returns, 1.
            dst[:, 2], dst[:, 3] = [item[0] for item in seq.behavior], seq.advantages
            if weighted != (getattr(seq, 'value_weights', None) is not None):
                raise ValueError('Mixed critic weights in rollout')
            if weighted:
                dst[:, 4] = seq.value_weights
            pos += n
        def transfer(arr):
            return torch.from_numpy(arr).to(self.device)
        def table(parts, width, pad=0):
            data = np.concatenate([np.full(width, pad, dtype=np.int16), *parts])
            return transfer(data.reshape(-1, width))
        board = np.concatenate([np.zeros(width_b, dtype=np.int16), *boards]).reshape(-1, width_b)
        if bound_links:
            self._links = link_ranges(board, info, indices)
            self.link_rows = [0, 0]
            self.dense_link_rows = 0
        if share_registration:
            if spec['version'] != 2 or width_b != 32:
                raise ValueError('Registration sharing needs version two boards')
            self.shared_registration = registration_width(board, info, sequences)
        if share_board:
            from board_layout import BoardLayout
            self._layout = BoardLayout(board, info, indices, self.device)
            self.board_rows_live = len(board) - 1
            self.board_rows_unique = len(self._layout.sources) - 1
        self.board = transfer(board)
        del board
        self.actions = table(actions, width_a)
        self.labels = table(labels, 1, -1).flatten() if beliefs else None
        # Keep counts on the host so the gather never synchronizes CUDA to
        # discover a ragged output size. Include repeated short-tail rows.
        self._counts = info[indices, 3] if pack_readout else None
        self.packed_action_rows = self.dense_action_slots = 0
        self.info, self.targets, self.states = map(transfer, (info, targets, states))
        self.rows = transfer(indices)
        self.hidden = transfer(np.stack(hidden))
        self.bpos = torch.arange(max(s[0] for s in self.shapes), device=self.device)
        self.apos = torch.arange(max(s[1] for s in self.shapes), device=self.device)
        self.valid = transfer((np.arange(length) < np.array([s[3] for s in self.shapes])[:, None]))

    def link_bounds(self, blocks, width):
        ids = [self.index[id(s), start] for s, start in blocks]
        if not ids or width != max(self.shapes[i][0] for i in ids):
            raise ValueError('Expected the dense board width for link routing')
        batch = self._links[ids]
        starts = batch[:, :, 0].min(0).tolist()
        ends = batch[:, :, 1].max(0).tolist()
        # Keep one zero send in an entirely empty channel. The dense sender
        # still participates in backward and receives a zero gradient.
        bounds = tuple((lo, hi) if hi else (0, 1) for lo, hi in zip(starts, ends))
        n = len(ids) * self.length
        self.dense_link_rows += n * width * 2
        for i, (lo, hi) in enumerate(bounds):
            self.link_rows[i] += n * (hi - lo)
        return bounds

    def board_layout(self, blocks, width):
        if not self.share_board:
            return None
        ids = [self.index[id(s), start] for s, start in blocks]
        if not ids or width != max(self.shapes[i][0] for i in ids):
            raise ValueError('Expected the dense board width for this minibatch')
        packed, inverse = self._layout.gather(self, ids, width)
        self.board_rows_projected += packed.size(1)
        return packed, inverse

    def readout_layout(self, blocks, width):
        if self._counts is None:
            return None
        ids = [self.index[id(s), start] for s, start in blocks]
        counts = self._counts[ids].ravel()
        if width < counts.max():
            raise ValueError('Readout width would omit a legal move')
        index = np.flatnonzero(np.arange(width) < counts[:, None])
        self.packed_action_rows += len(index)
        self.dense_action_slots += len(counts) * width
        # The recorded choice is local to each real menu. Prefix offsets
        # keep even singletons available for the next-state prediction.
        starts = np.cumsum(counts) - counts
        data = torch.from_numpy(np.concatenate((index, starts))).to(self.device, non_blocking=True)
        return data[:len(index)], data[len(index):]

    def gather(self, blocks, length, beliefs):
        if length != self.length:
            raise ValueError('Changed PPO block length')
        if beliefs and self.labels is None:
            raise ValueError('Belief labels were not staged')
        ids = [self.index[id(s), start] for s, start in blocks]
        b, a, labeled, _ = map(max, zip(*(self.shapes[i] for i in ids)))
        ix = torch.as_tensor(ids, device=self.device)
        return self._gather(ix, b, a, beliefs and labeled)

    def _gather(self, ix, b, a, include_labels):
        """Read a device block index, with output widths computed from the same host IDs."""
        rows = self.rows.index_select(0, ix).flatten()
        valid = self.valid.index_select(0, ix).flatten()
        hidden = self.hidden.index_select(0, ix)
        meta = self.info.index_select(0, rows)
        first, nb, offset, na, answer, after = meta.unbind(1)
        def addresses(begin, counts, cols):
            return ((begin[:, None] + cols) * (cols < counts[:, None])).flatten()
        bi = addresses(first, nb, self.bpos[:b])
        ai = addresses(offset, na, self.apos[:a])
        n = ix.numel()*self.length
        # Use the same strides as batch_rows, including padding at the end
        # of the last partial block, to preserve kernel choice and numerics.
        state = self.states.index_select(0, rows)
        board = self.board.index_select(0, bi).reshape(n, -1)
        actions = self.actions.index_select(0, ai).reshape(n, -1)
        buf = torch.cat((state, board, actions), dim=1).int()
        middle = STATE + board.size(1)
        inputs = buf[:, :STATE], buf[:, STATE:middle].view(n, b, -1), buf[:, middle:].view(n, a, -1)
        targets = self.targets.index_select(0, rows) * valid[:, None]
        following = self.states.index_select(0, after)
        valid_effects = valid & (after < self.states.size(0)-1)
        labels = (self.labels.index_select(0, bi).view(n, b).float().masked_fill(~valid[:, None], -1)
                  if include_labels else None)
        return inputs, hidden, targets, answer.contiguous(), following, valid_effects, labels
