"""E1259. Fork Grow A0 and B1 with their complete AdamW histories."""
import json

from stitch_registration import SEEDS
from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind


PARENTS = '6836fa1d83f496c1af6d655b5342e3d9c3af1fe5d1e46a2b17dedab41b15edf7'
STREAMS = {
    'stitch-a': ('grow-a', 0, 1753, '62cede84c9c9419272889787fd1435da07d6d5ac811491ddc851641e8117cc86'),
    'stitch-b': ('grow-b', 1, 1783, 'f4f20eede18067b9c74d1c85ae6e82f4f82e200b9af4edd68e2bcfcb032c1313'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong Grow origins')
    return _decode(raw, pin)


def seal(attempt):
    # Only the operator imports the E1239 reader. Check both E1201
    # terminal archives. No Reach updates enter either arm.
    import reach_parents
    manifest, blobs = reach_parents.seal(attempt)
    starts = reach_parents.decode(manifest, reach_parents.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'reach-'+job[-1], LANES[slot]
        doc['parents'][job] = admit(starts[key][lane], job, blobs[key][lane])
        weights[job] = blobs[key][lane]
    raw = canonical(doc)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    from stitch_rule import rate
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == rate(job, LANES.index(lane)) == record['parent']['rate'] == BASE,
            'Unexpected Stitch assignment')
    _restore(model, opt, state, args, record)
