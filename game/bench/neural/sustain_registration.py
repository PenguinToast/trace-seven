"""E1143. Four independent Scratch streams on the next 240 rotations after Age."""
from hashlib import sha256


START, ROUNDS, MID = 2512, 240, 120
SEEDS = {'sustain-a': (1637, 1657), 'sustain-b': (1663, 1667)}
TABLE = 'd80552e21189cb7f9f4799b4107ddd6040a4f21276b7e8739eb59b8b40aa59a9'
REGISTRATIONS = '4f4255054834e458a797fc46817bfbbb453c948223c4413f147f3a213c48beae'
WORKLOAD_BYTES = 99_620_405
WORKLOADS = {
    'sustain-a-0': '490c9abdb967a7b1986c2e9edcf34b5a05a1212dd0a55d32128d13e71243b2c7',
    'sustain-a-1': 'ed91dc367640a553f69eea5c49ede0081cc9150a4e86eaecee52cd4698c890fa',
    'sustain-b-0': '1822ad98b1f2b7741a57da960bead0f27dc5308be348e4b056a41bae78da2ed8',
    'sustain-b-1': '343ec4559b6518e4335dabc24367f65db2c6ad5645a5380e628595e9bad34fa4',
}


def table(*, generate=False):
    # Only the trusted operator imports the sampler. Workers need the pins alone.
    import age_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1115')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1143 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
