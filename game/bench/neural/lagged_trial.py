"""Isolate a rotating teacher-free opponent in a pinned E367 queue worker.

On step i, use the weights after max(0, i-lag) accepted updates.
Both arms dispatch exactly the same proportion of seats to a separate
frozen policy and remove those seats from PPO.
"""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path

import torch

from arena import play
from inference import RolloutGraphs
from lagged_actors import use_opponent
from lagged_credit import identify, learner_credit, local_roles, rotation

WORKER = 'fcf66cd07cddd34d5b120b855812967886092ae88872db5798472be05c424607'


def source(args, step, original):
    """Use only this arm's own committed history, including after a restart."""
    if type(step) is not int or step < 0 or args.rival_lag not in (0, 8):
        raise ValueError('Invalid opponent schedule')
    version = max(0, step - args.rival_lag)
    if version == 0:
        return version, args.checkpoint, original
    prefix = args.output / f'{version-1:04d}'
    receipt = json.loads(prefix.with_suffix('.ready.json').read_bytes())
    identity = receipt['identity']
    if (identity['initial'] != original or identity['args'][1] != str(args.output)
            or identity['args'][identity['args'].index('--rival-lag')+1] != str(args.rival_lag)
            or [r['iteration'] for r in receipt['log'] if 'iteration' in r] != [version-1]):
        raise ValueError('Changed rival ancestry')
    return version, prefix.with_suffix('.pt'), receipt['files']['.pt']


class Opponent:
    def __init__(self, args, model, graphs, teacher_free, original):
        if (teacher_free is not True or not original or args.epochs != 2 or not args.stream_audit
                or args.audit_workers <= 0 or not args.repair_mismatches or args.reference
                or getattr(args, 'overlap_credit', False) or args.transfer or not args.resident
                or not args.current_links or not args.forced_passes or not args.packed_rollout
                or any(hasattr(args, k) for k in ('paired_actor', 'recent_seed', 'runner_critic',
                                                 'block_sample', 'early_frame', 'resume', 'resumable'))
                or model.spec.get('profile') != 'manual-compact-9-pass'):
            raise ValueError('Expected audited teacher-free compact 9 training from a queued checkpoint')
        self.args, self.original = args, original
        self.rival = deepcopy(model).eval().requires_grad_(False)
        self.graph = None
        if graphs:
            g = graphs['net']
            self.graph = RolloutGraphs(self.rival, g.bf16, compact=g.compact, lean=g.lean)
        self.roles = None

    def begin(self, step, games):
        if self.roles is not None:
            raise ValueError('Previous round still active')
        args = self.args
        version, path, expected = source(args, step, self.original)
        data = path.read_bytes()
        if sha256(data).hexdigest() != expected:
            raise ValueError('Changed rival weights')
        state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        meta = state['metadata']
        if (meta.get('teacher_free') is not True or state['schema'] != self.rival.spec
                or state['catalog_hash'] != self.rival.catalog_hash or state['config'] != self.rival.config
                or version and (state['step'] != version*2 or meta['source'] != str(args.checkpoint)
                                or meta['rival_lag'] != args.rival_lag)):
            raise ValueError('Invalid opponent checkpoint')
        self.rival.load_state_dict(state['model'], strict=True, assign=False)
        self.rival.eval()
        if self.graph:
            self.graph.invalidate_catalog()
        self.roles = rotation(games, args.seed, step)
        self.snapshot = dict(rival_lag=args.rival_lag, rival_version=version, rival_sha256=expected)
        return self.snapshot

    def play(self, config, jobs, networks, **kwargs):
        roles = local_roles(jobs, self.roles)
        kwargs['record_order'] = True
        with use_opponent(self.rival, self.graph, roles):
            results, trajectories = play(config, jobs, networks, **kwargs)
        identify(jobs, results, trajectories, roles)
        return results, trajectories

    def credit(self, prepared, results, trajectories, sim):
        batch = learner_credit(prepared, results, trajectories, sim.trace, sim.digests, self.roles)
        batch[-1]['rotation'].update(self.snapshot)
        self.roles = None
        return batch


def same(a, b):
    if isinstance(a, torch.Tensor):
        return torch.equal(a, b)
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, (list, tuple)):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b, strict=True))
    return a == b


def inject(data):
    """Assemble only the isolated pilot. The historical worker remains untouched."""
    if sha256(data).hexdigest() != WORKER:
        raise ValueError('Unexpected native training source')
    code = data.decode()
    for old, new in (
        ("    p.add_argument('output', type=Path)",
         "    p.add_argument('output', type=Path)\n"
         "    p.add_argument('--rival-lag', required=True, type=int, choices=(0, 8))"),
        ('    for i, source in enumerate(rounds):',
         '    from lagged_trial import Opponent\n'
         '    rival = Opponent(args, model, graphs, teacher_free, source_hash)\n'
         '    for i, source in enumerate(rounds):'),
        ('        if args.stream_audit:\n            from native_audit import ChunkAudit, StreamAudit',
         "        treatment.update(rival.begin(i, info['games']))\n"
         '        if args.stream_audit:\n            from native_audit import ChunkAudit, StreamAudit'),
        (' = play(primary, jobs,', ' = rival.play(primary, jobs,'),
        (' = play(dict(settings, parallel=width),', ' = rival.play(dict(settings, parallel=width),'),
        ('        sequences, masks, digest, behavior, decisions, clock_info = prepared',
         '        prepared = rival.credit(prepared, results, trajectories, sim)\n'
         '        sequences, masks, digest, behavior, decisions, clock_info = prepared'),
    ):
        if code.count(old) != 1:
            raise ValueError('Changed trainer dispatch')
        code = code.replace(old, new)
    compile(code, 'native.py', 'exec')
    return code.encode()
