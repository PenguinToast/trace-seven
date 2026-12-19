"""E367. Explicitly transfer only known, frozen, pre-E356 full weights.

Build two new *evaluation* references with the five changed direct inputs
neutralized. The compact learner instead takes every original Scratch
parameter via the exact compact input equivalence established in E356.
Never import optimizer state, train on the reserved Past, or permit a
historical full policy to run as if its schema had not changed.
"""
from hashlib import sha256
from pathlib import Path

SCRATCH = '.neural/long-f/scratch-245760.pt'
PAST = '.neural/long-d/imitation-049152.pt'
ORIGINS = {
    SCRATCH: '783c9547ac8eafcfa077464874a8cbbf86975a57f4d29304b3f552dabb74de29',
    PAST: 'b66f8e37fdc3f5cd710507e12fb667bee58db807ad03c72b1f7d3cf00ff96816',
}
REFERENCES = {SCRATCH: '.neural/long-f/horizon-scratch.pt', PAST: '.neural/long-d/horizon-past.pt'}
OLD = '8b54ae9ce53962cfb51b0ee516d616d0a778ddba83d5979373394894b54327a9'
# option projects actions[:, :, 4:]. Board fields are shared across zones.
RESET = {'state.weight': [44, 45], 'option.weight': [18-4, 22-4, 23-4]}


def origin(root, name, base):
    from model import CURRENT_PROFILE, load, same_compact_inputs
    old = dict(base, encoder=OLD)
    profile = CURRENT_PROFILE + '-pass'
    path = root / name
    if (name not in ORIGINS or 'profile' in base
            or not same_compact_inputs(dict(old, profile=profile), dict(base, profile=profile))
            or path.resolve(strict=True) != path.absolute() or sha256(path.read_bytes()).hexdigest() != ORIGINS[name]):
        raise ValueError('Expected pinned full parent and E356 compact equivalence')
    _, state = load(path, old, 'cpu')
    if (state['metadata'].get('teacher_free') is not (name == SCRATCH)
            or state['config'] != dict(width=192, depth=3, mechanics=True)):
        raise ValueError('Changed source architecture or ancestry')
    return {k: state[k] for k in ('step', 'catalog_hash', 'config', 'model')}


def neutral(weights):
    import torch
    result = weights.copy()
    for key, columns in RESET.items():
        matrix = result[key] = weights[key].clone()
        if matrix.ndim != 2 or not torch.isfinite(matrix).all():
            raise ValueError('Invalid feature projection')
        matrix[:, columns] = 0
    return result


def verify(path, schema, expected):
    import torch
    from model import load
    net, state = load(path, schema, 'cpu')
    weights = net.state_dict()
    if (set(state) != set(expected) or any(state[k] != expected[k] for k in expected if k != 'model')
            or weights.keys() != expected['model'].keys()
            or not all(torch.equal(v, expected['model'][k]) for k, v in weights.items())):
        raise ValueError('Changed transferred policy, metadata or extra state')


def evaluation(state, name, base):
    return dict(state, schema=base, model=neutral(state['model']),
                metadata=dict(teacher_free=name == SCRATCH, transfer_from=ORIGINS[name],
                              evaluation_only=True, reset_columns=RESET))


def write(path, data):
    import torch
    with path.open('xb') as out:
        torch.save(data, out)
    verify(path, data['schema'], data)


def prepare(root, base):
    """Create fresh reference files in an isolated overlay, never overwrite an original."""
    for name, target in REFERENCES.items():
        write(root / target, evaluation(origin(root, name, base), name, base))


def transfer(source, path, base, profile, teacher_free):
    """queue_catalogue uses this for a byte-checked initialization on every restart."""
    from model import CURRENT_PROFILE
    if (source != Path(REFERENCES[SCRATCH]) or profile != CURRENT_PROFILE + '-pass' or teacher_free is not True):
        raise ValueError('Only the E367 compact Scratch initialization is allowed')
    state = origin(Path.cwd(), SCRATCH, base)
    verify(source, base, evaluation(state, SCRATCH, base))
    data = dict(state, schema=dict(base, profile=profile),
                metadata=dict(teacher_free=True, transfer_from=ORIGINS[SCRATCH], profile=profile))
    write(path, data)


def transfer_runs(source, past, path, base, profile):
    """Start both E402 arms from the same full parent, with a fresh optimizer.

    Compact 10 deliberately changes two server fields. Do not grant it
    historical schema equivalence or initialize from either evaluation copy.
    """
    from model import CURRENT_PROFILE, STRUCTURED_PROFILE
    if (profile not in (CURRENT_PROFILE + '-pass', STRUCTURED_PROFILE + '-pass')
            or source != Path(REFERENCES[SCRATCH]) or past != Path(REFERENCES[PAST])):
        raise ValueError('Expected pinned E367 inputs and a paired run history profile')
    state = origin(Path.cwd(), SCRATCH, base)
    verify(source, base, evaluation(state, SCRATCH, base))
    verify(past, base, evaluation(origin(Path.cwd(), PAST, base), PAST, base))
    write(path, dict(state, schema=dict(base, profile=profile),
                     metadata=dict(teacher_free=True, transfer_from=ORIGINS[SCRATCH], profile=profile)))
