"""E983. Use the same two independent E900 base parents as E907, without its head."""
import json
from types import FunctionType

import forecast_parents as original
from forecast_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require
import relay_parents as prior
from tempo_registration import SEEDS


STREAMS = {name: original.STREAMS['forecast-'+name[-1]] for name in SEEDS}


def _bind(fn, **bindings):
    return FunctionType(fn.__code__, dict(fn.__globals__, **bindings), fn.__name__, fn.__defaults__)


_check = _bind(original._check, STREAMS=STREAMS)
decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def rename(manifest, blobs):
    doc = json.loads(manifest)
    original.decode(manifest, digest(manifest))
    require(blobs.keys() == original.STREAMS.keys(), 'Missing rate parents')
    keys = {name: 'forecast-'+name[-1] for name in STREAMS}
    doc['parents'] = {name: doc['parents'][old] for name, old in keys.items()}
    raw = canonical(doc)
    parents = decode(raw, digest(raw))
    weights = {name: blobs[old] for name, old in keys.items()}
    for name, data in weights.items():
        admit(parents[name], name, data)
    return raw, weights


def seal(attempt):
    return rename(*original.seal(attempt))


def restore(model, opt, state, args, record):
    from tempo_rule import rate
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == rate(job, LANES.index(lane)) and record['parent']['rate'] == BASE,
            'Unexpected tempo assignment')
    _restore(model, opt, state, args, record)
