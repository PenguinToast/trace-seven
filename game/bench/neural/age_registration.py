"""E1115. Fresh paired registrations immediately after E1100.

Both arms in a job share the lane-zero chance stream. B reverses the
treatment order and uses its own trainer and chance seeds.
"""
from hashlib import sha256


START, ROUNDS, MID = 2472, 40, 16
SEEDS = {'age-a': (1621, 1621), 'age-b': (1627, 1627)}
TREATMENT = {'age-a': 1, 'age-b': 0}
TABLE = '5fdf3c98aa0fcc414a736e0889493b33419f81e0e748b2a38f4eebe746a4acad'
REGISTRATIONS = '5dc309ad5c0a64dccdbd7b5211db37c3162e23748963bf3471ca53077304d31b'
WORKLOAD_BYTES = 16_579_262
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('age-a', '8497856cfb26e65d8ee122b33e9e19ab9efd2ea054cdbfd0d460c43aed03fc65'),
    ('age-b', '8b23acdb4a5030a2c9ecf3ddfd740447d7f31b1664d7342c50c0e09562510a23'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('age-a', '368c13ae08efeb3cfff132121aaba8f3384ca5dd012c78cf7738de449c72a4de'),
    ('age-b', '298a900056f821636ca64057ea713d04bd232d8199fdaa66f138c9d8e18a6b4d'))}


def table(*, generate=False):
    # Sampler dependencies stay on the operator. Workers import only the pins.
    import sweep_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1100')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1115 registrations')
    return raw
