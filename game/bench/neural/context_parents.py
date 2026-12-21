"""E1047. Branch once per E991 lower-rate endpoint, preserving its AdamW state."""
import json

from context_schedule import SEEDS
from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind

PARENTS = 'beeb67beee32e7e05aeb82714500af15a2284f56c2ff296178713e5c4aa86675'
STREAMS = {
    'context-a': ('credit-a', 0, 1487, '80a3eed4065ee02a6b08d01b2ffccbe68ae13f9a7cbd59dbf99892aacbd1417c'),
    'context-b': ('credit-b', 1, 1499, 'b251eb335a79f9cfcdabb8e9d134385730b4d19a6b98f41718d27b222a3808b6'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Changed context origins')
    return _decode(raw, pin)


def seal(attempt):
    import cache_parents
    import cache_rule
    manifest, blobs = cache_parents.seal(attempt)
    starts = cache_parents.decode(manifest, cache_rule.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'cache-'+job[-1], LANES[slot]
        doc['parents'][job] = admit(starts[key][lane], job, blobs[key][lane])
        weights[job] = blobs[key][lane]
    raw = canonical(doc)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == record['parent']['rate'] == BASE, 'Unexpected context assignment')
    _restore(model, opt, state, args, record)
