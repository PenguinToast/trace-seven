"""E1174. Fresh registrations after the Runner delay trial.

Pair opening deals within each job. Give each of the four policies an
independent stream for sampling and learning. Timing modes alternate.
"""
from hashlib import sha256


START, ROUNDS, MID = 2792, 40, 16
SEEDS = {'route-a': (1697, 1699), 'route-b': (1709, 1721)}
# Preserve the paired worker slot labels. Neither label assigns the timing mode.
TREATMENT = {'route-a': 1, 'route-b': 0}
TABLE = '1c7c8ea666012ae3e3330d08239201756f6068e53e194ebe85d69f0444ad9450'
REGISTRATIONS = '408369ee537dad24e64410d92dc1082f2db244b9a3dbd1966f1953ab7fc8d267'
WORKLOAD_BYTES = 16_597_727
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('route-a', 'c18693768a36862ad9b48ca8cb4a533930d89b618bd777e5e95fae2402f5be2d'),
    ('route-b', 'eb204b312541cce424df4e7c3d764fdd52fe5b5d0ce447fe2cc3290c0e739e14'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('route-a', 'fc1f234e2a6435e50e766b71e7b7d7494cf73d3a390eecc6977f37bafc774b3e'),
    ('route-b', '57c2178a06839938d736d4914bd7ded3b9d73127a0aa77689b2b13ac8a3a869a'))}


def table(*, generate=False):
    # Sampler dependencies stay on the operator. Workers import only the pins.
    import lag_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1165')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1174 registrations')
    return raw
