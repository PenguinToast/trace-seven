"""E1115. Branch twice from each lower-rate E1027 endpoint, retaining AdamW age."""
import json

from age_registration import SEEDS
from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind


PARENTS = '36971bbb70f6ee0e9601f89226dfc145b68a694d00ce8aff577ab360f31c3fa7'
STREAMS = {
    'age-a': ('cache-a', 0, 1549, '381fe6301eb2ada671fa62f40f91aaffcf24bbc6f706912f1afff5d9c0ff728e'),
    'age-b': ('cache-b', 1, 1567, '2cd013dd717fd577b964de09b1b386bc2e8968349e84faf34637617942daf69e'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong E1027 origins')
    return _decode(raw, pin)


def seal(attempt):
    # Reuse E1100's authenticated E1027 reader. E1100 contributes no updates.
    import sweep_parents
    import sweep_rule
    manifest, blobs = sweep_parents.seal(attempt)
    starts = sweep_parents.decode(manifest, sweep_rule.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'sweep-'+job[-1], LANES[slot]
        doc['parents'][job] = admit(starts[key][lane], job, blobs[key][lane])
        weights[job] = blobs[key][lane]
    raw = canonical(doc)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    from age_rule import rate
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == rate(job, LANES.index(lane)) == record['parent']['rate'] == BASE,
            'Unexpected age assignment')
    _restore(model, opt, state, args, record)
