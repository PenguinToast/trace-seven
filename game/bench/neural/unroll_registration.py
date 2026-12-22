"""E1278. Paired Runner unroll comparisons on the next 40 training rounds."""
from hashlib import sha256


START, ROUNDS, MID = 3672, 40, 16
SEEDS = {'unroll-a': (1889, 1889), 'unroll-b': (1901, 1901)}
TREATMENT = {'unroll-a': 1, 'unroll-b': 0}
TABLE = '77c10ff3346a45a5ac43c32581954fe4339da4cccbaf357e8187cedd580ea869'
REGISTRATIONS = 'dfeabff766e534d963b2121b563787ece8701766e9687104a488e9a462e9b77f'
WORKLOAD_BYTES = 16_554_734
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('unroll-a', 'c83c65ab49916e2c0bc591810504c64e5cae2fb33e5e6fc60174ddab6835befe'),
    ('unroll-b', '75fd59a5a72379f47c27493e9ae309135dcc0d89125d60cf07872f3ebbe5b268'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('unroll-a', 'd08129a52ac192ecd98f9a233ba83bcb46cbd3b877b81da06b600315676e77a0'),
    ('unroll-b', 'a2a84e5b07dccc5a4239a02db63b2fd36ab1dd37756358d6415f0f28b86a8f17'))}


def table(*, generate=False):
    import fresh_registration
    import sequence_registration as previous
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1275')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1278 registrations')
    return raw
