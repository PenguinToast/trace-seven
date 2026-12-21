"""E1165. Fresh paired registrations immediately after E1148.

Both arms in a job share the lane-zero chance stream. B reverses the
treatment order and uses its own trainer and chance seeds.
"""
from hashlib import sha256


START, ROUNDS, MID = 2752, 40, 16
SEEDS = {'lag-a': (1669, 1669), 'lag-b': (1693, 1693)}
TREATMENT = {'lag-a': 1, 'lag-b': 0}
TABLE = 'e670fef77cc53c5f3b287a3c5018379e2f02794b89184d2a256021de8b26c2f7'
REGISTRATIONS = '842ee62cf8dc0a62db1593218255c4888029deb9666747e048a4589da9c6058e'
WORKLOAD_BYTES = 16_593_881
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('lag-a', '631645e652bbc19bd55a68f6832aa37f65f68b0154ca02ff46ba4966c3e7b1e7'),
    ('lag-b', '5dae380db63e4312b08b58be1af336b15298e6a58ef1b9b00249bc0ac603c485'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('lag-a', 'a87be27cc1aa7a06720c576a5a297b3bd6753d8fa07b4690194d825d45a83515'),
    ('lag-b', '126112687697e3b0e65cab9d6219981e4d4029caaeef4cc59ef1c90aa78f9df6'))}


def table(*, generate=False):
    # Sampler dependencies stay on the operator. Workers import only the pins.
    import sustain_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1148')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1165 registrations')
    return raw
