"""Opt-in native PPO restart boundary: one audited checkpoint plus its schedule.

The caller supplies a trusted digest from the backup, not a checksum inside
the checkpoint. No saved paths are followed. Runtime paths, machine-specific
settings and worker count may change on a new host. The learning recipe,
profile, deal order and budget must match the original invocation.
"""
import hashlib
import io
import os
import re

import torch

from model import load
from native_audit import POLICY_LIMIT


VERSION = 1
PORTABLE = {'workload', 'output', 'exe', 'runtime', 'checkpoint', 'transfer',
            'resumable', 'resume', 'resume_sha256', 'audit_workers',
            'device', 'bf16', 'cuda_graphs', 'compact_graphs', 'persistent_audit', 'audit_chunk',
            'staggered_audit', 'overlap_credit', 'early_frame'}


def _digest(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def _receipt(audit, i, source):
    checked = audit['checked']
    if (audit['iteration'] != i or audit['seed'] != source['seed']
            or len(checked) != source['games'] or not checked
            or not all(_digest(audit[k]) for k in ('rollout_sha256', 'behavior_sha256'))
            or any(row['deal'] != j or row['winner'] not in ('corp', 'runner')
                   or type(row['passes']) is not int or type(row['steps']) is not int
                   or not 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
                   or not _digest(row['digest']) for j, row in enumerate(checked))):
        raise ValueError('Incomplete audit at checkpoint boundary')


def _names(model, opt):
    names = {id(p): name for name, p in model.named_parameters()}
    return [[names[id(p)] for p in group['params']] for group in opt.param_groups]


def _optimizer(state, model, opt, names, mechanics):
    """Validate group order before AdamW can silently remap slots by position."""
    if _names(model, opt) != names:
        raise ValueError('Changed optimizer parameter order')
    saved = state['optimizer']
    groups = opt.state_dict()['param_groups']
    if len(groups) != len(saved['param_groups']):
        raise ValueError('Changed optimizer group count')
    params = {}
    for old, group, keys in zip(saved['param_groups'], groups, names, strict=True):
        # AdamW.load_state_dict uses this flag when moving the step tensor.
        # Restore CUDA fused state on CPU (or vice versa) without changing LR.
        old['fused'] = group['fused']
        if old != group:
            raise ValueError('Changed AdamW settings')
        for index, name in zip(group['params'], keys, strict=True):
            if not name.startswith('belief.') and (mechanics or not name.startswith('effects.')):
                params[index] = state['model'][name]
    if saved['state'].keys() != params.keys() or not params:
        raise ValueError('Incomplete optimizer state')
    steps = set()
    for index, p in params.items():
        slot = saved['state'][index]
        if (set(slot) != {'step', 'exp_avg', 'exp_avg_sq'} or slot['step'].ndim != 0
                or not torch.isfinite(slot['step']) or not float(slot['step']).is_integer()
                or any(slot[key].shape != p.shape or slot[key].dtype != p.dtype
                       or not torch.isfinite(slot[key]).all()
                       for key in ('exp_avg', 'exp_avg_sq'))):
            raise ValueError('Invalid AdamW moments')
        steps.add(slot['step'].item())
    if len(steps) != 1 or min(steps) < state['step']:
        raise ValueError('Incomplete AdamW steps')
    opt.load_state_dict(saved)


def start_with_moments(model, opt, path, initial):
    """E680. Fork from a verified Scratch parent, keeping only AdamW history.

    The fork's rollout, shuffle and torch RNG all start at the new seed.
    A subsequent resume uses Boundary.restore like any other native run.
    """
    from span_parents import PARENTS
    parent = next((p for p in PARENTS.values() if p['checkpoint'] == initial), None)
    if parent is None:
        from span_cross import ENDPOINTS, ADAM_STEPS, ROUNDS
        parent = next((dict(adam_steps=ADAM_STEPS[name], update=ROUNDS)
                       for name, digest in ENDPOINTS.items() if digest == initial), None)
    if parent is None:
        from continued_source import PARENTS as continuations
        parent = next((p for p in continuations.values() if p['checkpoint'] == initial), None)
    if parent is None:
        from after_training import parent as after_parent
        parent = after_parent(path, initial)
    if parent is None:
        from e769_inputs import parent as range_parent
        parent = range_parent(path, initial)
    if parent is None or opt.state:
        raise ValueError('Expected a fresh optimizer and a pinned Scratch parent')
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != initial:
        raise ValueError('Parent changed before AdamW load')
    state = torch.load(io.BytesIO(raw), weights_only=True, map_location='cpu')
    names = _names(model, opt)
    params = dict(model.named_parameters())
    if (state['schema'] != model.spec or state['config'] != model.config
            or state['metadata']['teacher_free'] is not True or state['step'] != 2*parent['update']
            or names != [list(params)] or [k for k in state['model'] if k in params] != names[0]
            or any(not torch.equal(p.detach().cpu(), state['model'][name]) for name, p in params.items())
            or any(s['step'].item() != parent['adam_steps'] for s in state['optimizer']['state'].values())):
        raise ValueError('Different Scratch policy or AdamW age')
    _optimizer(state, model, opt, names, True)


class Boundary:
    def __init__(self, args, raw):
        if args.audit_workers <= 0 or args.reference or args.epochs <= 0:
            raise ValueError('Resumable training requires audited, positive-epoch updates')
        if getattr(args, 'resume', None) and (args.checkpoint or args.transfer):
            raise ValueError('Cannot resume and initialize from other weights')
        self.workload = hashlib.sha256(raw).hexdigest()
        self.config = {k: v for k, v in vars(args).items() if k not in PORTABLE}
        self.device = args.device
        self.bf16 = args.bf16
        self.start = 0
        self.source = str(args.checkpoint)
        self.initial = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest() if args.checkpoint else None
        self.cuda_rng = None

    def read(self, args, spec, rounds):
        # Hash and load the same immutable bytes, even if the file is replaced.
        expected = args.resume_sha256.lower()
        data = args.resume.read_bytes()
        if not _digest(expected) or hashlib.sha256(data).hexdigest() != expected:
            raise ValueError('Resume checkpoint SHA256 mismatch')
        model, state = load(io.BytesIO(data), spec, 'cpu')
        meta = state['metadata']
        saved = meta.get('resume')
        if not isinstance(saved, dict) or type(saved.get('version')) is not int or saved['version'] != VERSION:
            raise ValueError('Expected a supported resumable native checkpoint')
        n = saved['next_iteration']
        if (type(n) is not int or not 0 < n < len(rounds) or saved['workload_sha256'] != self.workload
                or saved['config'] != self.config or state['step'] != n * args.epochs
                or meta['games'] != sum(r['games'] for r in rounds[:n]) or meta['profile'] != spec['profile']):
            raise ValueError('Changed recipe or workload, invalid cursor, or schedule already complete')
        self.initial = saved['initial_sha256']
        self.source = meta['source']
        tensors = model.state_dict()
        if (type(meta['teacher_free']) is not bool or saved['teacher_free'] is not meta['teacher_free']
                or (self.initial is None and (not meta['teacher_free'] or self.source != 'None'))
                or (self.initial is not None and not _digest(self.initial))
                or model.config.get('route_features') or state['config'] != model.config
                or any(t.dtype != tensors[k].dtype or not torch.isfinite(t).all()
                       for k, t in state['model'].items())):
            raise ValueError('Invalid checkpoint ancestry or weights')
        _receipt(saved['audit'], n-1, rounds[n-1])
        self.start = n
        return model.to(self.device), state

    def restore(self, model, state, opt, rng):
        saved = state['metadata']['resume']
        _optimizer(state, model, opt, saved['parameter_names'], self.config['mechanics_weight'])
        # arena.play builds fresh per-seat streams from torch.initial_seed(),
        # round seed, global index and side. No seat survives this boundary.
        streams = saved['rng']
        rng.bit_generator.state = streams['shuffle']
        torch.set_rng_state(streams['cpu'])
        if torch.initial_seed() != self.config['seed']:
            raise ValueError('Changed policy RNG seed')
        self.cuda_rng = streams['cuda']
        if self.device == 'cuda' and self.cuda_rng is not None:
            torch.cuda.set_rng_state(self.cuda_rng)

    def snapshot(self, model, opt, rng, i, source, teacher_free, checked, rollout, behavior):
        audit = dict(iteration=i, seed=source['seed'], checked=checked['checked'],
                     replayed=checked['replayed'], disputed=checked['disputed'],
                     rollout_sha256=rollout, behavior_sha256=behavior)
        _receipt(audit, i, source)
        return dict(version=VERSION, config=self.config, next_iteration=i+1,
                    workload_sha256=self.workload, initial_sha256=self.initial,
                    teacher_free=teacher_free, parameter_names=_names(model, opt), audit=audit,
                    torch_version=str(torch.__version__), device=self.device, bf16=self.bf16,
                    rng=dict(shuffle=rng.bit_generator.state, cpu=torch.get_rng_state(),
                             cuda=torch.cuda.get_rng_state() if self.device == 'cuda' else self.cuda_rng))

    @staticmethod
    def sync(path):
        # model.save closes and atomically publishes this temporary file
        # only after the checkpoint bytes have reached the filesystem.
        with path.open('r+b') as file:
            os.fsync(file.fileno())
