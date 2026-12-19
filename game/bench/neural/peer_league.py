"""E538. Same-age Scratch league. The only intervention is peer identity over time.

Keep the four peer assignments balanced at each update, including the first.
The learner always starts from E428 A0. No opponent or seed is selected
based on wins. A retry uses the original deal indices.
"""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from peer_sources import ADAM_STEPS, PEERS


SEEDS = (743, 751, 757, 761)
# Use the same seat schedule for every seed. The registered decks are
# identical by index. This balances each peer's decks as well as its age.
ROLE_SEED = 743
NAMES = ('peer-a', 'peer-b', 'peer-c', 'peer-d')
ROOT = Path('.neural/peers-e538')
PARENT = '533bc5eaeca449635b1c77c62099def4cdeaeb30a2789c36ab28ec5cbbb9c8f3'


def require(ok, message):
    if not ok:
        raise ValueError(message)


def assignment(seed, lane, step):
    require(type(seed) is int and seed in SEEDS and lane in ('lane0', 'lane1')
            and type(step) is int and 0 <= step < 40, 'Unknown peer trial or update')
    offset = SEEDS.index(seed)
    rotating = lane == ('lane0' if offset % 2 else 'lane1')
    index = (offset + (step if rotating else 0)) % 4
    return dict(peer=index, peer_sha256=PEERS[index], rotating=rotating, iteration=step)


def read(index, model):
    """Load only one authenticated frozen model. Never apply its optimizer."""
    import torch
    require(type(index) is int and 0 <= index < len(PEERS), 'Unknown peer')
    path = ROOT/f'peer-{index}.pt'
    require(path.resolve(strict=True) == path.absolute() and path.is_file()
            and 0 < path.stat().st_size <= 64 << 20, 'Invalid peer file')
    data = path.read_bytes()
    require(sha256(data).hexdigest() == PEERS[index], 'Changed frozen peer')
    state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
    meta, slots = state['metadata'], state['optimizer']['state']
    job = 'window-a' if index < 2 else 'window-b'
    require(meta['teacher_free'] is True and meta['games'] == 17280 and state['step'] == 80
            and meta['source'] == f'.neural/{job}/scratch.pt'
            and state['schema'] == model.spec and state['config'] == model.config
            and state['catalog_hash'] == model.catalog_hash
            and slots and all(s['step'].item() == ADAM_STEPS[index] for s in slots.values()),
            'Unexpected peer lineage or model')
    return state['model']


class League:
    def __init__(self, args, model, graphs, teacher_free, source_hash):
        from inference import RolloutGraphs

        require(teacher_free is True and source_hash == PARENT and args.seed in SEEDS
                and args.output.parent.name == NAMES[SEEDS.index(args.seed)]
                and args.output.name in ('lane0', 'lane1')
                and args.stream_audit and args.audit_workers and args.repair_mismatches
                and args.resident and args.packed_rollout and args.epochs == 2
                and not (args.reference or args.transfer or args.pipeline or args.split_cohorts)
                and model.spec['profile'] == 'manual-compact-9-pass', 'Expected paired Scratch jobs')
        self.seed, self.lane = args.seed, args.output.name
        self.roles, self.graph = None, None
        self.rival = deepcopy(model).eval().requires_grad_(False)
        if graphs:
            g = graphs['net']
            self.graph = RolloutGraphs(self.rival, g.bf16, compact=g.compact, lean=g.lean)

    def begin(self, step, games):
        from lagged_credit import rotation

        require(self.roles is None and games in (8, 432), 'Invalid peer rotation')
        self.snapshot = assignment(self.seed, self.lane, step)
        # Repeat the same load in both arms. Keep the graph storage addresses.
        self.rival.load_state_dict(read(self.snapshot['peer'], self.rival), strict=True, assign=False)
        self.rival.eval()
        if self.graph:
            self.graph.invalidate_catalog()
        self.roles = rotation(games, ROLE_SEED, step)
        return dict(self.snapshot)

    def play(self, config, jobs, networks, **kwargs):
        from arena import play
        from lagged_actors import use_opponent
        from lagged_credit import identify, local_roles

        roles = local_roles(jobs, self.roles)
        kwargs['record_order'] = True
        with use_opponent(self.rival, self.graph, roles):
            results, trajectories = play(config, jobs, networks, **kwargs)
        identify(jobs, results, trajectories, roles)
        return results, trajectories

    def credit(self, prepared, results, trajectories, sim):
        from lagged_credit import learner_credit

        # This runs once on the final audited tapes, after any TS replacements.
        batch = learner_credit(prepared, results, trajectories, sim.trace, sim.digests, self.roles)
        batch[-1]['rotation'].update(self.snapshot)
        self.roles = None
        return batch
