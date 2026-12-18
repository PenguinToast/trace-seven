"""Attach one zero-output relation head to a verified Scratch checkpoint.

The caller authenticates the original bytes. The default in-memory fork leaves
the caller's generators untouched. For the trainer, match_parent_rng consumes
the same CPU initialization draws as loading the ordinary policy. New tensors
use a separate seeded stream. Existing AdamW slots follow parameter names and
the new slots start lazily at their first update. Never reattach on resume.
"""
from contextlib import nullcontext
from copy import deepcopy
import re


RELATION_MODES = ('server', 'breaker', 'designs', 'copies', 'recent', 'turn_memory')


def validate_relation_fork(plan):
    if (type(plan) is not dict or set(plan) != {'at', 'parent', 'seed', 'mode'}
            or type(plan['at']) is not int or plan['at'] <= 0
            or type(plan['parent']) is not str or not re.fullmatch('[0-9a-f]{64}', plan['parent'])
            or type(plan['seed']) is not int or not 0 <= plan['seed'] < 2**63
            or type(plan['mode']) is not str or plan['mode'] not in RELATION_MODES):
        raise ValueError('Invalid relation fork specification')
    return plan


def relation_config(cfg, plan):
    """Keep the offline plan and report checks independent of torch."""
    validate_relation_fork(plan)
    if (type(cfg) is not dict or set(cfg) != {'width', 'depth', 'mechanics'}
            or type(cfg['width']) is not int or cfg['width'] != 192
            or type(cfg['depth']) is not int or cfg['depth'] != 3 or cfg['mechanics'] is not True):
        raise ValueError('Expected the three-block width-192 Scratch parent with mechanics')
    return dict(cfg, relation_attention=plan['mode'])


def _history(state, games, *, resumed):
    from latent_fork import _validate

    _validate(state, relation=resumed)
    meta = state['metadata']
    # train.py builds new run metadata. Don't silently discard treatments
    # or ancestry from a checkpoint outside the ordinary Scratch protocol.
    allowed = {'teacher_free', 'games', 'belief_mode', 'progress_schedule', 'used_progress',
               'used_past_style', 'used_past_ice_style', 'used_handicap'}
    if resumed:
        allowed.add('relation_fork')
    progress = meta.get('progress_schedule', {})
    if (meta['games'] != games or meta.get('belief_mode', 'shared') != 'shared'
            or set(meta) - allowed or any(v is not False for k, v in meta.items() if k.startswith('used_'))
            or not isinstance(progress, dict) or progress.get('initial', 0.) != 0.):
        raise ValueError('Expected ordinary matched Scratch ancestry at the specified boundary')


def relation_child(state, plan, *, match_parent_rng=False):
    """Return an independent CPU policy and checkpoint with a fresh residual."""
    import torch
    from latent_fork import _check_model, _optimizer
    from model import Policy

    expected = relation_config(state['config'], plan)
    _history(state, plan['at'], resumed=False)
    spec = deepcopy(state['schema'])
    with nullcontext() if match_parent_rng else torch.random.fork_rng(devices=[]):
        parent = Policy(spec, **state['config'])
    _check_model(parent, state)
    parent.load_state_dict(state['model'])
    child = deepcopy(parent)
    with torch.random.fork_rng(devices=[]):
        torch.random.default_generator.manual_seed(plan['seed'])
        child.enable_relation_attention(plan['mode'])
    if (child.config != expected or child.catalog_hash != parent.catalog_hash
            or child.relation.out.weight.count_nonzero()):
        raise ValueError('Unexpected or nonneutral relation head')
    optimizer = _optimizer(parent, child, state['optimizer'], copies=1)
    meta = deepcopy(state['metadata'])
    meta['relation_fork'] = deepcopy(plan)
    return child, dict(schema=spec, config=expected, model=child.state_dict(), catalog_hash=child.catalog_hash,
                       optimizer=optimizer, step=state['step'], metadata=meta)


def check_resume(net, state, plan, games):
    """Require the expanded model and all trained slots, including the new head."""
    from latent_fork import _check_model, _optimizer

    _history(state, games, resumed=True)
    expected = relation_config(dict(width=192, depth=3, mechanics=True), plan)
    if (games <= plan['at'] or state['metadata']['relation_fork'] != plan
            or state['config'] != expected or net.config != expected
            or getattr(net.relation, 'kind', None) != plan['mode']):
        raise ValueError('Incompatible resumed relation fork')
    _check_model(net, state)
    state['optimizer'] = _optimizer(net, net, state['optimizer'], copies=1)
