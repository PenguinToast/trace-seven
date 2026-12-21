"""E1100. Fresh ordinary registrations after E1056 with four independent chance streams."""
from hashlib import sha256


START, ROUNDS, MID = 2232, 240, 120
SEEDS = {'sweep-a': (1601, 1607), 'sweep-b': (1609, 1613)}
TABLE = '49c32d1f10a24f19789de03e330bfbd33a23f89d5be886984cea09bc3cf40615'
REGISTRATIONS = '2852a0879ed1fed2b8c83ebeb47e0e65e431c8ad105e16c24b5c76a436fca4fb'
WORKLOAD_BYTES = 99_433_759
WORKLOADS = {
    'sweep-a-0': 'fc32c50be243f90e3eeeb63211c617f5ff215ba339dbb1c446ff10fcb410bbdd',
    'sweep-a-1': '84dd2b0607e7d3f7587ed1bd3e62ed94a08d942c7d450e5bab80b7b2fdf3371d',
    'sweep-b-0': 'e1ea63049cf2d66dea9a2c4a472a06e8670aaeff9534c8c37e0f70d0ccd64e05',
    'sweep-b-1': 'f6debe259138f3bbad343ce4b684786dfbb90aabfee0beb806c5309344258d05',
}


def table(*, generate=False):
    # Training imports only the pins. The operator regenerates the ordinary
    # schedule independently of the E1091 diagnostic at the same boundary.
    import placement_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1056')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1100 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
