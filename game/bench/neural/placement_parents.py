"""E1056. Replicate the E983 rate comparison on two later E991 endpoints."""
import json

from placement_registration import SEEDS
from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind

PARENTS = 'c0dc1bb45b8374104da5a0ecfdb150da1000bf4041f29ab38303a285a151777e'
STREAMS = {
    'placement-a': ('credit-a', 0, 1487, '80a3eed4065ee02a6b08d01b2ffccbe68ae13f9a7cbd59dbf99892aacbd1417c'),
    'placement-b': ('credit-b', 1, 1499, 'b251eb335a79f9cfcdabb8e9d134385730b4d19a6b98f41718d27b222a3808b6'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong E991 origins')
    return _decode(raw, pin)


def seal(attempt):
    # Only the operator reads the terminal E991 archives. E1047 is the
    # scheduling predecessor and used the same two initial checkpoints.
    import context_parents
    manifest, blobs = context_parents.seal(attempt)
    doc = json.loads(manifest)
    labels = {job: 'context-'+job[-1] for job in SEEDS}
    doc['parents'] = {job: doc['parents'][old] for job, old in labels.items()}
    raw = canonical(doc)
    parents = decode(raw, digest(raw))
    weights = {job: blobs[old] for job, old in labels.items()}
    for job, data in weights.items():
        admit(parents[job], job, data)
    return raw, weights


def restore(model, opt, state, args, record):
    from placement_rule import rate
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == rate(job, LANES.index(lane)) and record['parent']['rate'] == BASE,
            'Unexpected placement assignment')
    _restore(model, opt, state, args, record)
