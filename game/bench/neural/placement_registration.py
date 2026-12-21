"""E1056. Fresh full-pool registrations immediately after the E1047 field.

Both rates use the same lane-zero opening and chance stream within a job.
The other job reverses the rate order and uses independent chance seeds.
"""
from hashlib import sha256


START, ROUNDS, MID = 2192, 40, 16
SEEDS = {'placement-a': (1583, 1583), 'placement-b': (1597, 1597)}
TREATMENT = {'placement-a': 1, 'placement-b': 0}
TABLE = '9bdb455821cf30d41f0533e0a0e4c26e3b823ee79b76c007273353c6d670f89e'
REGISTRATIONS = 'cef64a9a058e6394af1c5df006556a5d858fe92a07f8334f4e8b2c8c57690845'
WORKLOAD_BYTES = 16_597_574
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('placement-a', '530034980f5e94f974d33689542765cf030cc426fef1166050451bb005b0b991'),
    ('placement-b', 'cb58fd9d6df2257fd922bd483b9a9726e91864b8d76306bf756a4dc43a018aed'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('placement-a', '6c2089c99b8af3c27235b7c3d1d4921e09318de2798abf2f66753f98cf14841e'),
    ('placement-b', 'dc6532118cdf1e4bb8e251118ac601b2637ec6fc34ce1b7548ee7083e002dff9'))}


def table(*, generate=False):
    # The training worker uses only the pins. Keep sampler dependencies local to the operator.
    import context_schedule as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1047')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1056 registrations')
    return raw
