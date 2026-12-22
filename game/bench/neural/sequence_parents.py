"""E1276. Start both arms from one verified lower-rate Reach optimizer per device."""
import json

from sequence_registration import SEEDS, TREATMENT
from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind


PARENTS = '3e5e5968daf56ce8f11034edd06e36a8b19bd48129006d2186240402a039c213'
STREAMS = {
    'sequence-a': ('reach-a', 0, 1787, '01643ee3af6e8791bd3273238c46ecf22388a97159caf10950f9ebb032e3b97f'),
    'sequence-b': ('reach-b', 1, 1811, 'c3accb508a90f9c8db8ae6f9018435acab52becf3362f10d3aa44436570696ab'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong Reach origins')
    return _decode(raw, pin)


def seal(attempt):
    # Only the operator needs the previous package. Independently verify
    # both Reach publications before extracting a single parent per device.
    import ascent_parents
    manifest, blobs = ascent_parents.seal(attempt)
    starts = ascent_parents.decode(manifest, ascent_parents.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'ascent-'+job[-1], LANES[slot]
        doc['parents'][job] = admit(starts[key][lane], job, blobs[key][lane])
        weights[job] = blobs[key][lane]
    raw = canonical(doc)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == record['parent']['rate'] == BASE
            and record['forecast'] == ('shared' if LANES.index(lane) == TREATMENT[job] else 'probe'),
            'Unexpected Sequence assignment')
    _restore(model, opt, state, args, record)
