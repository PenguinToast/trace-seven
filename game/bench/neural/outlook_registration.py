"""E1351. Reserve 40 paired opening-credit updates directly after Traverse."""
from hashlib import sha256


START, ROUNDS, MID = 4232, 40, 16
SEEDS = {'outlook-a': (2053, 2053), 'outlook-b': (2063, 2063)}
TREATMENT = {'outlook-a': 1, 'outlook-b': 0}
TABLE = '8dc41b968a61987c8d72afb6569abe92a03169ab5195175315dfd2e3d49e19ef'
REGISTRATIONS = 'b1a021c24bbb6f92a7c96d0055e03f25817da045baafb45660d5531bae81bde8'
WORKLOAD_BYTES = 16_565_617
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('outlook-a', '1113321e7beded1a8765d31e850b1269c25c75733aa64e7fb837dc66cb50e200'),
    ('outlook-b', 'f5e3d5cc574192c049159a511e5659de64ead714055c1a3c673325179e4574c8'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('outlook-a', '73135c380c18e7e2b59604d28f7cb3eedcdcb5948ef0af3783879e15a4728935'),
    ('outlook-b', 'aaed53e4f2c39967d00dad7159ec6f5cc9cc1950f6b404efbd4099d92db6e552'))}


def table(*, generate=False):
    import fresh_registration
    import traverse_registration as previous
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1343')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1351 registrations')
    return raw
