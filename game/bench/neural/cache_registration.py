"""E1021. Proposed full-pool continuation after the E1010 pilot.

The four learners share deck pairs, with independent trainer seeds and
chance streams. Only the operator expands the registration table.
"""
from hashlib import sha256


START, ROUNDS, MID = 1912, 240, 120
SEEDS = {'cache-a': (1549, 1553), 'cache-b': (1559, 1567)}
TABLE = '65e1c0e2e41fa2d11d3caca668556d3ade1671fc5a0dd24dfefb827accc9f17e'
REGISTRATIONS = '30df0ab40c11f8667c446e0cee6f65615039613188d09f28f357bb6a348e410b'
WORKLOAD_BYTES = 99_625_636
WORKLOADS = {
    'cache-a-0': '381fe6301eb2ada671fa62f40f91aaffcf24bbc6f706912f1afff5d9c0ff728e',
    'cache-a-1': 'b7d5bceec8b9516df1d75e2c41523794224223f67c6b705c5af8e55327a52355',
    'cache-b-0': '6628b4029cffdc638aed7827aa4e053f4d117c9d9cee775e3017a71e94b45b4d',
    'cache-b-1': '2cd013dd717fd577b964de09b1b386bc2e8968349e84faf34637617942daf69e',
}


def table(*, generate=False):
    import anchor_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1010')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1021 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
