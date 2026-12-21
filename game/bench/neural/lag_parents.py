"""E1165. Branch twice from each lower-rate E1100 endpoint, retaining AdamW step counts."""
import json

from lag_registration import SEEDS
from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind


PARENTS = 'b7b62ca618448beba77e8244398afadfcfd8d17a025f12fd758c2a132d25c2e0'
STREAMS = {
    'lag-a': ('sweep-a', 0, 1601, 'fc32c50be243f90e3eeeb63211c617f5ff215ba339dbb1c446ff10fcb410bbdd'),
    'lag-b': ('sweep-b', 1, 1613, 'f6debe259138f3bbad343ce4b684786dfbb90aabfee0beb806c5309344258d05'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong E1100 origins')
    return _decode(raw, pin)


def seal(attempt):
    # Reuse E1148's authenticated E1100 reader. E1148 contributes no updates.
    import sustain_parents
    import sustain_rule
    manifest, blobs = sustain_parents.seal(attempt)
    starts = sustain_parents.decode(manifest, sustain_rule.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'sustain-'+job[-1], LANES[slot]
        doc['parents'][job] = admit(starts[key][lane], job, blobs[key][lane])
        weights[job] = blobs[key][lane]
    raw = canonical(doc)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    from lag_rule import rate
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == rate(job, LANES.index(lane)) == record['parent']['rate'] == BASE,
            'Unexpected lag assignment')
    _restore(model, opt, state, args, record)
