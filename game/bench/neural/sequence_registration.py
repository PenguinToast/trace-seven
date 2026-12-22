"""E1275. Pair both learners on the same 40 new rounds and random streams."""
from hashlib import sha256


START, ROUNDS, MID = 3632, 40, 16
SEEDS = {'sequence-a': (1873, 1873), 'sequence-b': (1879, 1879)}
TREATMENT = {'sequence-a': 1, 'sequence-b': 0}
TABLE = '63e359bc07f4eb105700191633392777f704b7350d563ba53d9d87fadc4af8e8'
REGISTRATIONS = 'f5aad36ca6eafbe2cb64b6cb0e6b3c48b18681c0d0c622a076254faebe192a15'
WORKLOAD_BYTES = 16_564_851
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('sequence-a', '9f7eb21dd8ec0834f0c3ddbfc0f23f513abf8bedb1aed2e648f2d0e5bcc9029d'),
    ('sequence-b', '061c1b44843b2876bdb3eb3df189aaa87c1bf2a4cda4e16a6467d3909ceee1e5'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('sequence-a', '88bfd645f8a1cec6f1c5774f234e202d3a98649b329b3858b8931b5e8a033de9'),
    ('sequence-b', '7a96a2671ea77234784b5266a4f265aa05c89685b93676c6842555ab890e8638'))}


def table(*, generate=False):
    import fresh_registration
    import ascent_registration as previous
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1268')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1275 registrations')
    return raw
