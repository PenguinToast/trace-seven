"""Expand the full-v2, width-192 Scratch parent once, keeping its eight queries.

The training driver verifies the parent bytes against the SHA in the plan before
loading. Resumed children go through the normal model and optimizer loader.
"""
from copy import deepcopy
import re


def validate_depth_fork(plan):
    """One pinned parent, one initialization seed and two possible board layouts."""
    if (type(plan) is not dict or set(plan) != {'at', 'parent', 'seed', 'depth', 'layout'}
            or type(plan['at']) is not int or plan['at'] <= 0
            or type(plan['parent']) is not str or not re.fullmatch('[0-9a-f]{64}', plan['parent'])
            or type(plan['seed']) is not int or not 0 <= plan['seed'] < 2**63
            or type(plan['depth']) is not int or plan['depth'] != 5
            or type(plan['layout']) is not str or plan['layout'] not in ('alternating', 'two-read')):
        raise ValueError('Invalid depth fork specification')
    return plan


def depth_config(cfg, plan):
    """Match Policy.config exactly, including omission of the default layout."""
    validate_depth_fork(plan)
    if (type(cfg) is not dict or set(cfg) != {'width', 'depth', 'mechanics'}
            or type(cfg['width']) is not int or cfg['width'] != 192
            or type(cfg['depth']) is not int or cfg['depth'] != 3 or cfg['mechanics'] is not True):
        raise ValueError('Expected the three-block width-192 Scratch parent with mechanics')
    child = dict(cfg, depth=plan['depth'])
    if plan['layout'] == 'two-read':
        child['depth_layout'] = 'two-read'
    return child


def depth_child(state, plan):
    """Return a CPU policy and independent checkpoint, preserving shared AdamW slots."""
    # Keep plan validation and offline reports independent of torch.
    from latent_fork import fork

    expected = depth_config(state['config'], plan)
    meta = state['metadata']
    if (meta.get('games') != plan['at'] or 'depth_fork' in meta or 'latent_fork' in meta):
        raise ValueError('Expected an unforked Scratch checkpoint at the planned boundary')
    # fork validates full v2, teacher-free provenance, catalog and complete AdamW
    # state. Identical CPU seeding leaves both arms with the same parameters.
    net, child = fork(state, depth=plan['depth'], depth_layout=plan['layout'], seed=plan['seed'])
    if child['config'] != expected:
        raise ValueError('Unexpected depth fork configuration')
    child['metadata']['depth_fork'] = deepcopy(plan)
    return net, child
