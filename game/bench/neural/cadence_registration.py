"""E1304. Pair both Cadence arms on fresh rounds after the Summit reservation."""
from hashlib import sha256


START, ROUNDS, MID = 3952, 40, 16
SEEDS = {'cadence-a': (1993, 1993), 'cadence-b': (1997, 1997)}
TREATMENT = {'cadence-a': 1, 'cadence-b': 0}
TABLE = '056862ec6001deb83c4f92d99d51c2ab40e03a79224d346dc19da7ac2d657efa'
REGISTRATIONS = 'e23b0d945e0231be0708b5988377e52ad8527c00fc624184c281563d711e6e3a'
WORKLOAD_BYTES = 16_601_826
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('cadence-a', 'b25274c7df80ff0306d02cf434e63d15ba6779228f29b82f0ba092bb45242c06'),
    ('cadence-b', 'cd17af3222a8771563a206d6f3b9400ac9ce0ebece35d79eb5e579e9c56e2a3e'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('cadence-a', '3ccf57cc6671d568245a96b8892aa97ce1703c912db172b7313aa804e7d72478'),
    ('cadence-b', '6d9f63e1968247f36974978073d9cea34bb8bedfac43889a46a0430a26c0428d'))}


def table(*, generate=False):
    # Leave the entire Summit slice reserved, regardless of launch order.
    import fresh_registration
    import summit_registration as previous
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1290')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1304 registrations')
    return raw
