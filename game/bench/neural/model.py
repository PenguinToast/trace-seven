"""One deck-conditioned policy for both sides. Only seat-visible tensors enter forward()."""
import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

from collect import positive, sim_command

STATE, BOARD, ACTION = 48, 20, 24
INDEX_MODES = ('dense', 'members', 'lookup', 'both', 'embedding', 'select', 'padding')
DEPTH_LAYOUTS = ('alternating', 'two-read')
PROFILE = 'manual-compact-2'
LIVE_PROFILE = 'manual-compact-3'
SUB_PROFILE = 'manual-compact-4'
TEXT_PROFILE = 'manual-compact-5'
HISTORY_PROFILE = 'manual-compact-6'
CORP_PROFILE = 'manual-compact-7'
ACCESS_PROFILE = 'manual-compact-8'
CURRENT_PROFILE = 'manual-compact-9'
STRUCTURED_PROFILE = 'manual-compact-10'
CHOICE_PROFILE = 'manual-compact-11'
COMPACT_BASES = (PROFILE, LIVE_PROFILE, SUB_PROFILE, TEXT_PROFILE, HISTORY_PROFILE, CORP_PROFILE,
                 ACCESS_PROFILE, CURRENT_PROFILE)
# These independent compact 9 variants require forced Continue bypass.
COMPACT_PROFILES = (frozenset(p + suffix for p in COMPACT_BASES for suffix in ('', '-pass'))
                    | {STRUCTURED_PROFILE + '-pass', CHOICE_PROFILE + '-pass'})
# Credits, clicks, points, cards remaining, hand size, bad publicity,
# tags, unused memory and server count on the next observation of this seat.
CHANGES = (5, 6, 7, 9, 10, 12, 13, 14, 15, 17, 18, 20, 21, 23)
CATALOG = Path(__file__).resolve().parents[2] / 'data' / 'cards.json'


def history_profile(corp_text, access_links, current_links=False, structured_runs=False, linked_choices=False):
    """Compact 10 changes Runner history. Compact 11 ranks linked choices and remembers that rank."""
    if type(linked_choices) is not bool or linked_choices and (not current_links or structured_runs):
        raise ValueError('Linked choices require current links without structured runs')
    if type(structured_runs) is not bool or structured_runs and not current_links:
        raise ValueError('Structured runs require current links')
    if type(current_links) is not bool or current_links and not access_links:
        raise ValueError('Current links require compact access links')
    if type(corp_text) is not bool or type(access_links) is not bool or (corp_text and access_links):
        raise ValueError('Choose at most one of Corp text and access links')
    if structured_runs:
        return STRUCTURED_PROFILE
    if linked_choices:
        return CHOICE_PROFILE
    if current_links:
        return CURRENT_PROFILE
    return ACCESS_PROFILE if access_links else CORP_PROFILE if corp_text else HISTORY_PROFILE


def add_layout_options(parser):
    # Omission leaves historical resume recipes and dispatch hashes unchanged.
    parser.add_argument('--latent-tokens', type=positive, default=argparse.SUPPRESS,
                        help='latent query count for a fresh model (default 8)')
    parser.add_argument('--depth-layout', choices=DEPTH_LAYOUTS, default=argparse.SUPPRESS,
                        help='alternate board and latent attention, or read the board only in blocks 1 and 3')


def layout_options(args, config=None):
    """On load, explicit flags assert the stored architecture. Never reinterpret saved weights."""
    options = {}
    for key, default in (('latent_tokens', 8), ('depth_layout', 'alternating')):
        if hasattr(args, key):
            options[key] = getattr(args, key)
            if config is not None and config.get(key, default) != options[key]:
                raise ValueError(f'Checkpoint has a different {key}')
    return options


def schema(version=1, runtime='node'):
    spec = json.loads(subprocess.check_output([*sim_command(runtime), 'schema', str(version)]))
    board, actions = {1: (BOARD, ACTION), 2: (32, 36)}[version]
    if spec['version'] != version or spec['dimensions'] != dict(state=STATE, board=board, actions=actions):
        raise ValueError('Update tensor layout for the new encoder')
    return spec


def checkpoint_version(path):
    return torch.load(path, map_location='cpu', weights_only=True, mmap=True)['schema']['version']


def checkpoint_profile(path):
    spec = torch.load(path, map_location='cpu', weights_only=True, mmap=True)['schema']
    name = spec.get('profile')
    if 'profile' in spec and (spec['version'] != 2 or not isinstance(name, str) or name not in COMPACT_PROFILES):
        raise ValueError('Unknown manual policy observation profile')
    return name


def card_features(ids):
    """Shared bag of rules tokens plus printed stats, independent of tournament bans."""
    prints = {c['id']: c for c in json.loads(CATALOG.read_text(encoding='utf8'))}
    rows = []
    for key in ids:
        c = prints[key]
        text = ' '.join([c['text'], *(f['text'] for f in c['faces'])]).lower()
        tokens = re.findall(r'\[\w+\]|\w+|[+−→]', text)
        fields = {field + '=' + c[field]: 1. for field in ('side', 'type', 'faction')}
        fields.update({'subtype=' + t: 1. for t in c['subtypes']})
        for stat in ('cost', 'strength', 'trash', 'advancement', 'points', 'memory', 'link', 'influence'):
            fields[stat] = -0.5 if c[stat] is None else c[stat] / 5.
        fields['unique'] = float(c['unique'])
        for t in tokens:
            fields['word=' + t] = fields.get('word=' + t, 0.) + 1. / len(tokens) ** .5
        rows.append(fields)
    vocab = {k: i for i, k in enumerate(sorted(set().union(*rows)))}
    table = torch.zeros(len(ids) + 1, len(vocab))
    for i, row in enumerate(rows, 1):
        for name, weight in row.items():
            table[i, vocab[name]] = weight
    return table


def batch_rows(rows, device, spec=None):
    """One transfer for a variable-size batch. The label tail is read only by the trainer."""
    n = len(rows)
    b = max(int(row[0]) for row in rows)
    a = max(int(row[1]) for row in rows)
    board = spec['dimensions']['board'] if spec else BOARD
    actions = spec['dimensions']['actions'] if spec else ACTION
    start = 4 + STATE
    split = start + b * board
    end = split + a * actions
    buf = np.zeros((n, end), dtype=np.int16)
    for dst, row in zip(buf, rows):
        middle = start + int(row[0]) * board
        length = int(row[1]) * actions
        dst[:middle] = row[:middle]
        dst[split:split + length] = row[middle:middle + length]
    x = torch.from_numpy(buf[:, 4:]).to(device=device, dtype=torch.int32)
    return (x[:, :STATE], x[:, STATE:split - 4].view(n, b, board), x[:, split - 4:].view(n, a, actions))


def _prepend(registered, live):
    """Expand in sequence-major order. Backward sums over these same steps."""
    grouped = live.unflatten(0, (len(registered), -1))
    repeated = registered[:, None].expand(-1, grouped.size(1), -1, -1)
    return torch.cat((repeated, grouped), 2).flatten(0, 1)


class Block(nn.Module):
    """Cross-attend a small bank of queries to all pieces or to one another."""
    def __init__(self, w):
        super().__init__()
        self.query = nn.Linear(w, w)
        self.kv = nn.Linear(w, 2 * w)
        self.out = nn.Linear(w, w)
        self.norm = nn.LayerNorm(w)
        self.ff = nn.Sequential(nn.LayerNorm(w), nn.Linear(w, 4 * w), nn.GELU(), nn.Linear(4 * w, w))

    def forward(self, x, source=None, valid=None, readout_index=None, registered=None, board_kv=None):
        def heads(t):
            return t.unflatten(-1, (8, -1)).transpose(1, 2)
        q = self.norm(x)
        kv = self.kv(q if source is None else source)
        if registered is not None:
            kv = _prepend(self.kv(registered), kv)
        if board_kv is not None:
            # Project each representative once with this block's current
            # parameters. Expand before softmax to preserve multiplicity.
            pieces, inverse = board_kv
            keys = self.kv(pieces).squeeze(0).index_select(0, inverse)
            kv = torch.cat((keys.view(len(x), -1, kv.size(-1)), kv), dim=1)
        k, v = kv.chunk(2, dim=-1)
        mask = None if valid is None else valid[:, None, None, :]
        result = F.scaled_dot_product_attention(heads(self.query(q)), heads(k), heads(v), mask)
        x = x + self.out(result.transpose(1, 2).flatten(2))
        # Only the final readout has independent move queries. Preserve the
        # full attention shapes and omit padding from its pointwise layers.
        if readout_index is not None:
            x = x.flatten(0, 1).index_select(0, readout_index)
        return x + self.ff(x)


class ActionAttention(nn.Module):
    """Give each move a direct read of both registrations and the current board."""
    def __init__(self, w):
        super().__init__()
        self.norm = nn.LayerNorm(w)
        self.query = nn.Linear(w, 64, bias=False)
        self.kv = nn.Linear(w, 128, bias=False)
        self.out = nn.Linear(64, w, bias=False)
        nn.init.zeros_(self.out.weight)

    def forward(self, moves, pieces, board, side, legal):
        zone = board[:, :, 1]
        registrations = (zone == 1) | (zone == 2)
        # Compact profiles omit held/suppressed status. Read the projected
        # attachments there, without inferring which abilities can be used.
        installed = (zone == 13) | (zone == 15) | (zone == 16) | ((zone == 17) & (board[:, :, 26] >= 0))
        live = (zone == 3) | (zone == 4) | (zone == 5 + side) | (zone == 14)
        live = live | (installed & ((board[:, :, 19] & 2) == 0))
        # One mask per head, shared by this seat's moves. An empty head
        # receives exactly one zero key/value, including on padded steps.
        valid = torch.stack((registrations, live), 1)
        valid = torch.cat((valid, ~valid.any(-1, keepdim=True)), -1)

        def heads(t):
            return t.unflatten(-1, (2, 32)).transpose(1, 2)
        q = self.query(self.norm(moves))
        k, v = F.pad(self.kv(pieces), (0, 0, 0, 1)).chunk(2, dim=-1)
        result = F.scaled_dot_product_attention(heads(q), heads(k), heads(v), valid[:, :, None, :])
        delta = self.out(result.transpose(1, 2).flatten(2))
        return delta.masked_fill(~legal[:, :, None], 0)


def _row_indices(local, offsets, width):
    # Reject bad pointers just as gather/scatter would. Adding the offset
    # alone could silently read or write the adjacent observation instead.
    invalid = (local < 0) | (local >= width)
    return (local + offsets).masked_fill_(invalid, offsets.numel() * width).flatten()


def state_width(net):
    """Seat state may include extra raw history alongside the GRU."""
    return getattr(net, 'state_width', net.width)


class ActionContext(nn.Module):
    """An initially neutral, seat-specific diagonal product on the existing readout."""

    def __init__(self, width, gain):
        super().__init__()
        if type(gain) is not float or not 0 < gain < float('inf'):
            raise ValueError('Expected a finite positive interaction gain')
        self.gain = gain
        self.weight = nn.Parameter(torch.zeros(2, width))

    def forward(self, readout, context, side, index=None, count=None):
        # Select before multiplication. Avoid a [rows, moves, 2, width] tensor.
        # Use the same context as the actor. Hidden answers never enter here.
        coeff = torch.where(side.bool(), self.weight[1], self.weight[0]) * context.float()
        if index is None:
            return (readout.float() * coeff[:, None]).sum(-1) * self.gain
        packed = coeff.index_select(0, index // count)
        delta = (readout.float() * packed).sum(-1) * self.gain
        dense = delta.new_zeros(len(context) * count)
        return dense.index_copy_(0, index, delta).view(len(context), count)


class Policy(nn.Module):
    def __init__(self, spec, width=256, depth=4, mechanics=False, server_context=False, kind_balance=0.,
                 route_features=False, route_scale=1., action_attention=False, latent_tokens=8,
                 depth_layout='alternating', separate_value_context=False, relation_attention=None,
                 seat_projection=False, interaction_gain=None):
        super().__init__()
        if width % 8 or width < 8 or type(depth) is not int or depth < 1:
            raise ValueError('Use a positive depth and width divisible by eight')
        if type(latent_tokens) is not int or latent_tokens < 1:
            raise ValueError('Expected a positive integer number of latent tokens')
        if depth_layout not in DEPTH_LAYOUTS:
            raise ValueError(f'Unknown depth layout {depth_layout!r}')
        if depth_layout == 'two-read' and depth < 3:
            raise ValueError('The two-read layout requires a depth of at least three')
        w = self.state_width = self.width = width
        self.config = dict(width=w, depth=depth, mechanics=mechanics)
        # Retain the original checkpoint config and parameter order by default.
        if latent_tokens != 8:
            self.config['latent_tokens'] = latent_tokens
        if depth_layout != 'alternating':
            self.config['depth_layout'] = depth_layout
        # Later blocks can reason over the latents without reading the board again.
        self._board_reads = range(0, depth, 2) if depth_layout == 'alternating' else (0, 2)
        self.spec = spec
        self.linked = spec['version'] == 2
        self._index_mode = 'dense'
        self._pack_moves = False
        self.configure_actions(server_context, kind_balance)
        self._catalog = None
        table = card_features(spec['cardIds'])
        self.catalog_hash = hashlib.sha256(table.numpy().tobytes()).hexdigest()
        self.register_buffer('prints', table, persistent=False)
        self.design = nn.Embedding(table.size(0), w, padding_idx=0)
        self.text = nn.Linear(table.size(1), w, bias=False)
        self.zone = nn.Embedding(32, w, padding_idx=0)
        self.kind = nn.Embedding(128, w, padding_idx=0)
        self.state = nn.Linear(STATE, w)
        self.piece = nn.Linear(spec['dimensions']['board'] - (4 if self.linked else 2), w)
        self.option = nn.Linear(spec['dimensions']['actions'] - 4, w)
        if self.linked:
            self.send = nn.Sequential(nn.Linear(w, w // 4), nn.GELU())
            self.receive = nn.Linear(w // 4, w, bias=False)
            self.local_norm = nn.LayerNorm(w)
            self.prior = nn.Linear(w, w, bias=False)
            self.phase = nn.Embedding(96, w)
        self.input_norm = nn.LayerNorm(w)
        self.queries = nn.Parameter(torch.randn(latent_tokens, w) * .2)
        self.blocks = nn.ModuleList(Block(w) for _ in range(depth))
        self.history = nn.GRU(w, w, batch_first=True)
        self.context = nn.Sequential(nn.Linear(2 * w, w), nn.LayerNorm(w))
        self.source = nn.Linear(w, w, bias=False)
        self.target = nn.Linear(w, w, bias=False)
        self.readout = Block(w)
        self.policy = nn.Sequential(nn.LayerNorm(w), nn.Linear(w, w), nn.GELU(), nn.Linear(w, 2))
        self.value = nn.Sequential(nn.Linear(w, w), nn.GELU(), nn.Linear(w, 2), nn.Tanh())
        self.belief = nn.Sequential(nn.Linear(w, w // 2), nn.GELU(), nn.Linear(w // 2, 1))
        self.effects = nn.Sequential(nn.LayerNorm(w), nn.Linear(w, len(CHANGES))) if mechanics else None

        self.value_context = None
        if separate_value_context:
            self.enable_value_context()
        self.routes = None
        if route_features:
            self.enable_routes(route_scale)
        elif route_scale != 1.:
            raise ValueError('Route scale without a route head')
        self.action_attention = None
        if action_attention:
            self.enable_action_attention()
        self.relation = None
        if relation_attention is not None:
            self.enable_relation_attention(relation_attention)
        self.runner_projection = None
        if seat_projection:
            self.enable_seat_projection()
        self.interaction = None
        if interaction_gain is not None:
            self.enable_interaction(interaction_gain)

    def enable_interaction(self, gain):
        """Append after the parent's parameters, preserving its RNG and AdamW order."""
        if self.interaction is not None:
            if type(gain) is not float or gain != self.interaction.gain:
                raise ValueError('Cannot change the interaction gain')
            return
        if not self.linked or set(self.config) != {'width', 'depth', 'mechanics'}:
            raise ValueError('Expected the original v2 architecture')
        self.interaction = ActionContext(self.width, gain).to(self.queries).train(self.training)
        self.config['interaction_gain'] = gain

    def grouped_architecture(self):
        expected = dict(width=192, depth=3, mechanics=True)
        if self.interaction is not None:
            expected['interaction_gain'] = self.interaction.gain
        return self.config == expected

    def enable_seat_projection(self):
        """Fork just the policy's hidden linear layer, preserving the initial policy and RNG."""
        from copy import deepcopy
        if self.runner_projection is None:
            self.runner_projection = deepcopy(self.policy[1])
            self.config['seat_projection'] = True

    def enable_relation_attention(self, kind):
        """Append a neutral attention head without changing the parent's RNG or parameter order."""
        from relations import RegisteredDeckContext, RelationAttention
        if not self.linked:
            raise ValueError('Relation attention requires version two observations')
        if self.relation is not None:
            if self.relation.kind != kind:
                raise ValueError('Cannot change an existing relation attention mode')
            return
        with torch.random.fork_rng(devices=[]):
            if kind in ('recent', 'turn_memory'):
                if kind == 'turn_memory':
                    if 'profile' in self.spec:
                        raise ValueError('Turn memory requires full v2 observations')
                    from turn_memory import TurnMemory
                    head = TurnMemory(self.width)
                else:
                    from recent import Recent
                    head = Recent(self.width)
                self.state_width = self.width + head.extra
            elif kind in ('designs', 'copies'):
                head = RegisteredDeckContext(self.width, kind)
            else:
                head = RelationAttention(self.width, kind, self.spec['cardIds'], CATALOG)
        self.relation = head.to(self.queries).train(self.training)
        self.config['relation_attention'] = kind

    def enable_value_context(self):
        """Fork the current state/history projection without drawing random weights."""
        from copy import deepcopy
        if self.value_context is None:
            self.value_context = deepcopy(self.context)
            self.config['separate_value_context'] = True

    def enable_action_attention(self):
        """Append a neutral residual without shifting the existing optimizer or sampling stream."""
        if not self.linked:
            raise ValueError('Action attention requires version two observations')
        if self.action_attention is None:
            with torch.random.fork_rng(devices=[]):
                head = ActionAttention(self.width)
            self.action_attention = head.to(self.queries).train(self.training)
            self.config['action_attention'] = True

    def enable_routes(self, scale=1.):
        """Register last so adding the head leaves every AdamW parameter index intact."""
        from routes import Routes
        if not self.linked or self.spec.get('profile'):
            raise ValueError('Route features require full version two observations')
        if self.routes is None:
            head = Routes(self.spec['cardIds'], scale)
            if scale != 1.:
                self.config['route_scale'] = scale
            self.catalog_hash = hashlib.sha256(
                bytes.fromhex(self.catalog_hash) + head.rules.numpy().tobytes()).hexdigest()
            self.routes = head.to(self.device)
            self.config['route_features'] = True

    def configure_actions(self, server_context=False, kind_balance=None):
        """Opt in at a training boundary. Keep the choices with the weights."""
        if server_context and not self.linked:
            raise ValueError('Server context requires version two links')
        if kind_balance is not None and not 0 <= kind_balance <= 1:
            raise ValueError('Expected kind balance between zero and one')
        # Leave old checkpoint configurations byte-for-byte comparable.
        if server_context:
            self.config['server_context'] = True
        if kind_balance:
            self.config['kind_balance'] = kind_balance
        elif kind_balance == 0:
            self.config.pop('kind_balance', None)

    def destinations(self, board, actions):
        target = actions[:, :, 3].long()
        if self.config.get('server_context'):
            # An advance, score or rez names a piece but usually has no
            # separate target. Follow its one-based link to the server whose
            # summary already includes messages from the surrounding cards.
            source = actions[:, :, 2].long()
            server = F.pad(board[:, :, 21], (1, 0)).gather(1, source).long()
            kind = actions[:, :, 1]
            target = torch.where((target == 0) & (kind >= 5) & (kind <= 7), server, target)
        return target

    @property
    def device(self):
        return self.queries.device

    def train(self, mode=True):
        self._catalog = None
        return super().train(mode)

    def configure_indexing(self, mode='dense'):
        """Training-only execution experiment. Neither checkpoints nor inference use this setting."""
        if mode not in INDEX_MODES:
            raise ValueError(f'Unknown indexing mode {mode!r}')
        if not self.linked and mode in ('members', 'both'):
            raise ValueError('Member indexing requires version two links')
        self._index_mode = mode

    def configure_move_packing(self, enabled=False):
        """PPO experiment using Resident's legal readout slots. Runtime only."""
        if type(enabled) is not bool or (enabled and not self.linked):
            raise ValueError('Move packing requires a boolean and version two links')
        self._pack_moves = enabled

    def _packed_moves(self, board, actions, address, designs, index):
        # The host layout includes singletons and repeated tail observations.
        # Index the strided menus directly, without a dense contiguous copy
        # or a device-to-host count of legal rows.
        n, width = actions.shape[:2]
        owner = torch.div(index, width, rounding_mode='floor')
        slot = index.remainder(width)
        rows = actions[owner, slot]
        source = rows[:, 2].long()
        target = (self.destinations(board, actions)[owner, slot] if self.config.get('server_context')
                  else rows[:, 3].long())
        # Reject bad local pointers before adding offsets. Slot zero is the
        # separate null vector already prepended to each observation.
        stride = address.size(1)
        local = torch.stack((source, target))
        invalid = (local < 0) | (local >= stride)
        offsets = (local + owner * stride).masked_fill_(invalid, n * stride)
        pair = address.flatten(0, 1).index_select(0, offsets.flatten())
        src, dst = pair.view(2, -1, self.width).unbind(0)
        # Use the same catalogue indexing (including padding-mode bounds
        # checks) as the dense menu. A legal move may have no design ID.
        moves = (designs(rows[None]).squeeze(0) + self.kind(rows[:, 1])
                 + self.option(rows[:, 4:].float().asinh()))
        moves = moves + self.source(src) + self.target(dst)
        # Restore every original position before masked attention and GRU.
        dense = moves.new_zeros((n * width, self.width))
        return dense.index_copy_(0, index, moves).view(n, width, self.width)

    def _members(self, pieces, board, offsets=None, prefix=0, link_bounds=None):
        # Pool every attachment into its host, every server's members into
        # that server. The message includes both identity and ordered position.
        # Null links send zero to their own slot to avoid a shared write hotspot.
        messages = self.send(pieces)
        inbox = torch.zeros_like(messages if offsets is None else messages.flatten(0, 1))
        origin = torch.arange(board.size(1), device=board.device)
        for channel, destination in enumerate((board[:, :, 20], board[:, :, 21])):
            outgoing, null = messages, origin
            if link_bounds is not None:
                # Only omit sources proven to send zero. The inbox, pointer
                # addresses and order of additions remain dense and unchanged.
                lo, hi = link_bounds[channel]
                if not 0 <= lo < hi <= board.size(1):
                    raise ValueError('Invalid link source bounds')
                destination = destination[:, lo:hi]
                outgoing, null = messages.narrow(1, lo, hi - lo), origin[lo:hi]
            index = torch.where(destination > 0, destination - (1 + prefix), null)
            sent = outgoing * (destination > 0).unsqueeze(-1)
            if offsets is None:
                inbox.scatter_add_(1, index.unsqueeze(-1).expand_as(sent), sent)
            else:
                rows = _row_indices(index, offsets, board.size(1))
                inbox.index_add_(0, rows, sent.flatten(0, 1))
        if offsets is not None:
            inbox = inbox.view_as(messages)
        return self.local_norm(pieces + self.receive(inbox))

    def forward(self, state, board, actions, hidden, selected=None, detach_belief=False, return_chosen=False,
                *, compute_belief=True, readout_layout=None, critic_share=1., registered=0, board_layout=None,
                link_bounds=None, memory_credit=None, return_value_logit=False):
        # No positional embeddings on sets. Preserve actual ice and deck
        # positions explicitly. A zero pointer is a missing source or target.
        training = self.training and torch.is_grad_enabled()
        if return_value_logit and not training:
            raise ValueError('Raw value logits are for training only')
        if memory_credit is not None and (
                not training or memory_credit not in ('detached', 'connected') or hidden.ndim != 2
                or hidden.size(1) != self.width or not len(hidden) or state.ndim != 2 or state.size(1) != STATE
                or board.ndim != 3 or board.size(2) != self.spec['dimensions']['board']
                or actions.ndim != 3 or actions.size(2) != self.spec['dimensions']['actions']
                or not (len(state) == len(board) == len(actions) == len(hidden) * 32)):
            raise ValueError('Memory credit requires detached or connected training on 32 steps per history')
        side = state[:, :1].long()
        n = state.shape[0]
        mode = self._index_mode if training else 'dense'
        if link_bounds is not None and (not training or not self.linked or compute_belief or registered
                                        or board_layout is not None or readout_layout is not None
                                        or mode not in ('dense', 'padding') or len(link_bounds) != 2):
            raise ValueError('Bounded links require dense v2 PPO without beliefs or packing')
        pack_moves = self._pack_moves and training
        if pack_moves and readout_layout is None:
            raise ValueError('Move packing requires a legal readout layout')
        if mode in ('members', 'lookup', 'both'):
            batch = torch.arange(n, device=board.device)[:, None]
        cards = self._catalog
        if cards is None or not torch.is_inference_mode_enabled():
            cards = self.design.weight + self.text(self.prints) * 8.
            if not self.training and torch.is_inference_mode_enabled():
                self._catalog = cards
        # Test repeated reads of the *computed* catalogue during PPO. Zero
        # can denote a hidden design in a real slot. It has a gradient too.
        # Differentiating every belief output can include padded pieces.
        # Keep that path dense, including its gradient accumulation order.
        spread = mode == 'padding' and not compute_belief
        if spread:
            # Distribute the zero-gradient pad slots across 128 destinations
            # instead of accumulating them all on the hidden-card embedding.
            padded = torch.cat((cards, cards[:1].detach().expand(128, -1)))
            dummy = torch.arange(n, device=board.device)[:, None] % 128 + len(cards)

        def designs(table):
            rows = table[:, :, 0]
            if spread:
                # Only a zero zone or action kind denotes padding. Refuse
                # malformed print indices before they can alias a dummy row.
                invalid = (rows < 0) | (rows >= len(cards))
                index = torch.where(table[:, :, 1] == 0, dummy[:len(rows)], rows)
                return padded[index.masked_fill_(invalid, len(padded))]
            if mode == 'embedding':
                return F.embedding(rows.contiguous(), cards)
            if mode == 'select':
                return cards.index_select(0, rows.reshape(-1)).view(*rows.shape, self.width)
            return cards[rows]

        def project(rows):
            fields = torch.cat([rows[:, :, 2:20], rows[:, :, 22:]], -1) if self.linked else rows[:, :, 2:]
            return self.input_norm(designs(rows) + self.zone(rows[:, :, 1]) + self.piece(fields.float().asinh()))

        # Resident has checked every static row and both directions of the
        # links. Registration entries receive no messages and receive has
        # no bias. Compute their transforms once per block, always with the
        # current parameters. Keep the original addresses for all lookups.
        shared = None
        board_kv = None
        live = board
        if board_layout is not None:
            if (registered or compute_belief or not self.linked or not self.training
                    or not torch.is_grad_enabled() or mode not in ('dense', 'padding')):
                raise ValueError('Board reuse requires unshared v2 PPO without belief supervision')
            live, inverse = board_layout
            if (live.ndim != 3 or live.size(0) != 1 or live.size(2) != board.size(2)
                    or inverse.shape != (n * board.size(1),)):
                raise ValueError('Incompatible packed board layout')
        if registered:
            if (not self.linked or not self.training or not torch.is_grad_enabled()
                    or not 0 < registered < board.size(1) or n % len(hidden)):
                raise ValueError('Expected registered sequence blocks during version two training')
            shared = self.local_norm(project(board[::n//len(hidden), :registered]))
            live = board[:, registered:]
        pieces = project(live)
        if self.linked:
            offsets = batch * live.size(1) if mode in ('members', 'both') else None
            pieces = self._members(pieces, live, offsets, registered, link_bounds)
        live_pieces = pieces
        if board_layout is not None:
            # Only the packed copy has rewritten links. Restore the original
            # board slots before looking up actions, targets and prior moves.
            board_kv = pieces, inverse
            pieces = pieces.squeeze(0).index_select(0, inverse).view(n, board.size(1), self.width)
        if shared is not None:
            pieces = _prepend(shared, pieces)
        deck = recent = None
        if self.relation is not None and self.relation.kind in ('recent', 'turn_memory'):
            if hidden.ndim != 2 or hidden.size(1) != self.state_width or memory_credit is not None:
                raise ValueError('Recent attention needs a complete seat history and ordinary GRU training')
            hidden, recent = hidden.split([self.width, self.relation.extra], dim=1)
            hidden = hidden.contiguous()
        elif self.relation is not None and self.relation.kind in ('designs', 'copies'):
            deck = self.relation(pieces, board)
        elif self.relation is not None:
            # Only the restored board has local links and one row per copy.
            # A reused projection can acquire different neighbours on every
            # step, so the backbone must read the expanded results too.
            pieces = pieces + self.relation(pieces, board)
            live_pieces = pieces[:, registered:]
            board_kv = None
        # Optional pointer_read experiment. Keep inference and belief losses
        # dense. Share a view so source and target gradients still combine
        # before joining the prior action and attention gradients.
        reader = getattr(self, '_pointer_read', None) if training and not compute_belief else None
        if reader and (not self.linked or mode not in ('dense', 'padding') or registered
                       or board_layout is not None or readout_layout is not None):
            raise ValueError('Pointer reads require ordinary dense v2 PPO')
        direct, previous = reader or (None, None)
        address = pieces.view_as(pieces) if direct else F.pad(pieces, (0, 0, 1, 0))
        # Flattened index modes keep a separate null slot per observation.
        starts = batch * address.size(1) if mode in ('lookup', 'both') else None

        def lookup(index):
            if direct:
                return direct(address, index)
            if starts is not None:
                rows = _row_indices(index, starts, address.size(1))
                return address.flatten(0, 1).index_select(0, rows).view(n, -1, self.width)
            return address.gather(1, index.unsqueeze(-1).expand(-1, -1, self.width))

        legal = actions[:, :, 1] != 0
        if pack_moves:
            moves = self._packed_moves(board, actions, address, designs, readout_layout[0])
        else:
            moves = designs(actions) + self.kind(actions[:, :, 1]) + self.option(actions[:, :, 4:].float().asinh())
            source = lookup(actions[:, :, 2].long())
            target = lookup(self.destinations(board, actions))
        z = self.queries + self.state(state.float().asinh())[:, None]
        if self.linked:
            # Bind a candidate to its actual server or piece before both
            # recurrent encoding and value estimation. Keep the two phases
            # of a run (active window and traversal) separate.
            if not pack_moves:
                moves = moves + self.source(source) + self.target(target)
            prior = board[:, :, 1] == 22
            chosen = (prior * board[:, :, 3]).sum(1)
            last = previous(pieces, prior) if previous else prior[:, None].float() @ pieces
            timing = self.phase(state[:, 3]) + self.phase(state[:, 4] + 32) + self.phase(state[:, 24] + 64)
            z = z + .4 * timing[:, None] + self.prior(last + self.kind(chosen)[:, None])
        if deck is not None:
            z = z + deck
        normalized_moves = self.input_norm(moves)
        options = normalized_moves if board_kv is not None else torch.cat([live_pieces, normalized_moves], 1)
        valid = torch.cat([board[:, :, 1] != 0, legal], 1)
        for i, block in enumerate(self.blocks):
            z = block(z, options, valid, registered=shared, board_kv=board_kv) if i in self._board_reads else block(z)
        current = z.mean(1)
        # A batch is one step per seat in the arena, or a batch of contiguous
        # seat histories flattened in sequence-major order during training.
        sequence = current.reshape(len(hidden), -1, self.width)
        if memory_credit is None:
            past, final = self.history(sequence, hidden.unsqueeze(0))
        else:
            # Both arms carry the recomputed midpoint within the same seat.
            # Only the path for gradients from the second half changes.
            first, middle = self.history(sequence[:, :16], hidden.unsqueeze(0))
            if memory_credit == 'detached':
                middle = middle.detach()
            second, final = self.history(sequence[:, 16:], middle)
            past = torch.cat((first, second), dim=1)
        joint = torch.cat([current, past.reshape(n, self.width)], 1)
        context = self.context(joint)
        if recent is not None:
            delta, saved = self.relation(context, state, chosen, legal, recent)
            context = context + delta.to(context.dtype)
            final = torch.cat((final.float(), saved.unsqueeze(0)), dim=2)
        if not self.linked:
            moves = moves + self.source(source) + self.target(target)
        index = readout_layout[0] if readout_layout is not None else None
        moves = moves + context[:, None]
        if self.action_attention is not None:
            moves = moves + self.action_attention(moves, pieces, board, side, legal)
        readout = self.readout(moves, z, readout_index=index)
        if self.runner_projection is None:
            scores = self.policy(readout)
        else:
            # The packed readout has one row per legal option, in flattened
            # menu order. A seat can contribute many different menu lengths.
            runner = (side[:, None] if index is None else
                      side.index_select(0, index // actions.size(1))).bool()
            norm, corp, act, project = self.policy
            x = norm(readout)
            scores = project(act(torch.where(runner, self.runner_projection(x), corp(x))))
        if index is not None:
            # Restore only the two scores, not the wide move representations.
            dense = scores.new_zeros((n * actions.size(1), 2))
            scores = dense.index_copy_(0, index, scores).view(n, -1, 2)
        logits = scores.gather(2, side[:, None].expand(-1, scores.size(1), -1)).squeeze(2).float()
        if self.interaction is not None:
            logits = logits + self.interaction(readout, context, side, index, actions.size(1))
        if self.routes is not None:
            logits = logits + self.routes(state, board, actions)
        balance = self.config.get('kind_balance', 0.)
        if balance:
            # A card with many possible destinations would otherwise receive
            # more initial mass simply because the menu expands every option.
            kinds = actions[:, :, 1].long()
            counts = kinds.new_zeros(n, self.kind.num_embeddings)
            counts.scatter_add_(1, kinds, torch.ones_like(kinds))
            logits = logits - balance * counts.gather(1, kinds).float().log()
        # Only the critic's gradient into shared features changes. Preserve
        # the forward value, the value head's own learning rate and every
        # other use of context (including the actor and both auxiliaries).
        critic_input = context if self.value_context is None else joint
        if critic_share != 1.:
            detached = critic_input.detach()
            critic_input = detached + critic_share * (critic_input - detached)
        if self.value_context is not None:
            critic_input = self.value_context(critic_input)
        if return_value_logit:
            # Preserve the ordinary forward value, even in autocast. Inverting
            # a rounded +/-1 prediction would lose the gradient at saturation.
            project, activate, read, squash = self.value
            raw = read(activate(project(critic_input)))
            value_logit = raw.gather(1, side).squeeze(1).float()
            value = squash(raw).gather(1, side).squeeze(1).float()
        else:
            value = self.value(critic_input).gather(1, side).squeeze(1).float()
        belief = None
        if compute_belief:
            features = pieces + context[:, None]
            belief = self.belief(features.detach() if detach_belief else features).squeeze(2).float()
        prediction = logits.masked_fill(~legal, -torch.inf), value, belief, final[0].float()
        if selected is None:
            return (*prediction, value_logit) if return_value_logit else prediction
        # Training only. The recorded action indexes a finished representation.
        # It can never alter the policy, value, beliefs or recurrent state.
        chosen = (readout[torch.arange(n, device=state.device), selected] if readout_layout is None else
                  readout.index_select(0, readout_layout[1] + selected))
        output = (*prediction, self.effects(chosen).float())
        if return_chosen:
            output = (*output, chosen)
        return (*output, value_logit) if return_value_logit else output


def _check_relation(spec, config, metadata):
    if 'recent_seed' in metadata:
        # Native forks start *after* conversion to compact features. They
        # have a separate optimizer and an audited restart boundary, never
        # the selective-timing learner's full v2 fork or optimizer ancestry.
        from recent import check_native
        check_native(spec, config, metadata)
        return
    if 'relation_attention' in config or 'relation_fork' in metadata:
        from relation_fork import validate_relation_fork
        plan = validate_relation_fork(metadata.get('relation_fork'))
        if (spec['version'] != 2 or 'profile' in spec or config.get('relation_attention') != plan['mode']):
            raise ValueError('Expected matching full v2 relation checkpoint and fork metadata')
        if plan['mode'] == 'turn_memory':
            from relation_fork import relation_config
            if (metadata.get('teacher_free') is not True or type(metadata.get('games')) is not int
                    or metadata['games'] < plan['at']
                    or config != relation_config(dict(width=192, depth=3, mechanics=True), plan)):
                raise ValueError('Expected a teacher-free full v2 Scratch turn memory checkpoint')


def save(path, model, optimizer, step, *, hazard=None, milestones=None, before_publish=None, **metadata):
    # Both memory rules have identical tensor shapes and parameter names.
    if getattr(getattr(model, 'relation', None), 'kind', None) != model.config.get('relation_attention'):
        raise ValueError('Relation implementation does not match its configuration')
    _check_relation(model.spec, model.config, metadata)
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_suffix('.partial')
    state = dict(schema=model.spec, catalog_hash=model.catalog_hash, config=model.config,
                 step=step, model=model.state_dict(), optimizer=optimizer.state_dict(), metadata=metadata)
    if hazard is not None:
        metadata.update(hazard_mode=hazard.mode, used_hazard=True)
        state['hazard'] = hazard.snapshot()
    if milestones is not None:
        metadata.update(milestones_mode=milestones.mode, used_milestones=True)
        state['milestones'] = milestones.snapshot()
    if before_publish is None:
        torch.save(state, temp)
    else:
        # A file handle gives the internal archive a stable name across
        # output paths. Validate it before replacing a previous update.
        with temp.open('wb') as f:
            torch.save(state, f)
        before_publish(temp)
    temp.replace(path)


def same_compact_inputs(stored, requested):
    """E356 replayed these two exact wire profiles across the semantic menu change.

    Full v2 uses the replaced columns directly. Never retag a full policy,
    enable reverse loading or ignore a future encoder or vocabulary change.
    """
    return (stored.get('version') == 2 and stored.get('profile') in (HISTORY_PROFILE+'-pass', CURRENT_PROFILE+'-pass')
            and stored.get('encoder') == '8b54ae9ce53962cfb51b0ee516d616d0a778ddba83d5979373394894b54327a9'
            and requested.get('encoder') == 'a00f4fce899a9c4e336bfe57ac31a0ac1f0113bb19271949da79613b5275ff9e'
            and dict(stored, encoder=requested['encoder']) == requested)


def load(path, spec, device):
    checkpoint = torch.load(path, map_location='cpu', weights_only=True)
    checkpoint.setdefault('metadata', {})
    if checkpoint['schema'] != spec and not same_compact_inputs(checkpoint['schema'], spec):
        raise ValueError('Incompatible card vocabulary or encoder')
    _check_relation(spec, checkpoint['config'], checkpoint['metadata'])
    model = Policy(spec, **checkpoint['config'])
    if model.catalog_hash != checkpoint['catalog_hash']:
        raise ValueError('Printed card features changed')
    model.load_state_dict(checkpoint['model'])
    return model.to(device), checkpoint
