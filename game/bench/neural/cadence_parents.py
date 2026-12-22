"""E1304. Reopen the very same Reach A0/B1 states used by E1276."""
from cadence_registration import SEEDS, TREATMENT
import sequence_parents as first
from sequence_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, _bind


PARENTS = '6dee0863905757f2e9bcb80036d75e40b24db95dee253db9baa6c313cb1f51a2'
STREAMS = {job: first.STREAMS['sequence-'+job[-1]] for job in SEEDS}
_check = _bind(first._check, STREAMS=STREAMS)
_decode = _bind(first._decode, STREAMS=STREAMS, _check=_check)
admit = _bind(first.admit, _check=_check)
_source = _bind(first._source, STREAMS=STREAMS)
_restore = _bind(first._restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong Cadence origins')
    return _decode(raw, pin)


seal = _bind(first.seal, STREAMS=STREAMS, admit=admit, decode=decode)
restore = _bind(first.restore, STREAMS=STREAMS, SEEDS=SEEDS, TREATMENT=TREATMENT, _restore=_restore)
