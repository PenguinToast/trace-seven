"""E423. Hold masked Runners at the current actor, vary only the Corp clone.

Keep E392's independent sampling streams, balanced exclusions, repair protocol
and full two-seat audit. The dispatch mask is narrower than the PPO mask.
"""
from hashlib import sha256
import json

import torch

from arena import play
from lagged_actors import use_opponent
from lagged_credit import identify, local_roles, rotation
import lagged_trial


def _dispatch(roles):
    return tuple('corp' if role == 'corp' else None for role in roles)


def _digest(roles):
    return sha256(json.dumps(roles, separators=(',', ':')).encode()).hexdigest()


def _check_commit(args, version, games, original):
    """Also check the treatment on a resumed learner and on any older clone.

    The queue authenticates the committed prefix and the E392 loader checks
    the rival bytes. Map just the metadata here, without copying the tensors.
    """
    index = version - 1
    prefix = args.output / f'{index:04d}'
    marker = json.loads(prefix.with_suffix('.ready.json').read_bytes())
    identity = marker['identity']
    argv = identity['args']
    if (identity['initial'] != original or argv[1] != str(args.output)
            or argv.count('--corp-rival-only') != 1
            or argv[argv.index('--rival-lag')+1] != str(args.rival_lag)
            or argv[argv.index('--seed')+1] != str(args.seed)):
        raise ValueError('Changed Corp-only rotation identity')
    state = torch.load(prefix.with_suffix('.pt'), map_location='cpu', weights_only=True, mmap=True)
    meta = state['metadata']
    rival_version, _, rival_hash = lagged_trial.source(args, index, original)
    roles = rotation(games, args.seed, index)
    expected = dict(corp_rival_only=True, dispatch_sha256=_digest(_dispatch(roles)),
                    rival_lag=args.rival_lag, rival_version=rival_version, rival_sha256=rival_hash)
    update = marker['log'][-4]
    if (state['step'] != version*2 or meta.get('teacher_free') is not True
            or meta.get('source') != str(args.checkpoint) or meta.get('games') != games*version
            or update['iteration'] != index or update['rotation']['roles_sha256'] != _digest(roles)
            or any(type(record.get(k)) is not type(v) or record[k] != v
                   for record in (meta, update['rotation']) for k, v in expected.items())):
        raise ValueError('Changed Corp-only rotation checkpoint')


class Opponent(lagged_trial.Opponent):
    def __init__(self, args, model, graphs, teacher_free, original):
        if (getattr(args, 'corp_rival_only', None) is not True
                or type(args.rival_lag) is not int or args.rival_lag not in (0, 8)):
            raise ValueError('Expected Corp-only rotation')
        super().__init__(args, model, graphs, teacher_free, original)

    def begin(self, step, games):
        # queue_native may start with a committed learner newer than its
        # opponent. Check both even if the latter is still the parent.
        restored = step if not hasattr(self, 'snapshot') else 0
        snapshot = super().begin(step, games)
        for version in sorted({restored, snapshot['rival_version']} - {0}):
            _check_commit(self.args, version, games, self.original)
        snapshot.update(corp_rival_only=True, dispatch_sha256=_digest(_dispatch(self.roles)))
        return snapshot

    def play(self, config, jobs, networks, **kwargs):
        roles = local_roles(jobs, self.roles)
        dispatch = _dispatch(roles)
        kwargs['record_order'] = True
        with use_opponent(self.rival, self.graph, dispatch):
            results, trajectories = play(config, jobs, networks, **kwargs)
        # Tag the actual packed dispatch before local TS retries are spliced
        # into global deal order. Keep both original exclusions unchanged.
        identify(jobs, results, trajectories, roles)
        for tape in trajectories:
            tape.corp_clone = dispatch[tape.job] == tape.rotation[1]
        return results, trajectories

    def credit(self, prepared, results, trajectories, sim):
        # Only the final accepted tapes count. Verify each seat's routing,
        # including the current-weight Runners that remain excluded from PPO.
        dispatch = _dispatch(self.roles)
        if (len(trajectories) != 2*len(dispatch) or _digest(dispatch) != self.snapshot['dispatch_sha256']
                or any(getattr(t, 'corp_clone', None) is not (i % 2 == 0 and dispatch[i//2] == 'corp')
                       for i, t in enumerate(trajectories))):
            raise ValueError('Changed accepted Corp-only dispatch')
        return super().credit(prepared, results, trajectories, sim)


def inject(data):
    """Extend the E392 worker without changing the symmetric experiment."""
    code = lagged_trial.inject(data).decode()
    for old, new in (
        ('    from lagged_trial import Opponent', '    from corp_lag import Opponent'),
        ("    p.add_argument('--rival-lag', required=True, type=int, choices=(0, 8))",
         "    p.add_argument('--rival-lag', required=True, type=int, choices=(0, 8))\n"
         "    p.add_argument('--corp-rival-only', required=True, action='store_true')"),
    ):
        if code.count(old) != 1:
            raise ValueError('Changed E392 rival hook')
        code = code.replace(old, new)
    compile(code, 'native.py', 'exec')
    return code.encode()
