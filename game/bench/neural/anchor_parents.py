"""E1010. Preserve the two unmodified E900 baseline optimizer lineages."""
import json

import forecast_parents as original
from forecast_parents import BASE, LANES, PROFILE, canonical, digest, require
import tempo_parents as prior
from tempo_parents import _bind
from anchor_registration import SEEDS


# Worker identity in a NEW ready marker is distinct from the original
# native.py authenticated by original._check for the parent endpoint.
WORKER = '50fa4aca975dbf83dddac254ac699871cd9631507aa5dfb691c83fea261343ad'
STREAMS = {name: original.STREAMS['forecast-'+name[-1]] for name in SEEDS}
_check = _bind(original._check, STREAMS=STREAMS)
decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior._restore, _check=_check, _source=_source)
rename = _bind(prior.rename, STREAMS=STREAMS, decode=decode, admit=admit)
seal = _bind(prior.seal, rename=rename)


def restore(model, opt, state, args, record):
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == record['parent']['rate'] == BASE, 'Unexpected replay optimizer')
    _restore(model, opt, state, args, record)
    meta = state['metadata']
    if meta['source'] == str(args.checkpoint):
        marker = args.output/f"{state['step']//2-1:04d}.ready.json"
        history = meta.get('history')
        require(isinstance(history, dict) and 'payload' in history
                and {k: v for k, v in history.items() if k != 'payload'}
                == json.loads(marker.read_bytes())['log'][-1]['history'],
                'Checkpoint history does not match its ready marker')
    else:
        require('history' not in meta, 'Unexpected historical learner at opening')
