"""E1010. Matched historical-policy trial immediately after E991.

Both lanes of each pair use the lane-zero chance stream. The two
independent jobs have separate training and deal seeds.
"""
from hashlib import sha256


START, ROUNDS, MID = 1872, 40, 16
SEEDS = {'anchor-a': (1531, 1531), 'anchor-b': (1543, 1543)}
TABLE = 'ca852b00105e8571b12c9e4e0881d457fcba959852ef2f03655c5948565bc20e'
REGISTRATIONS = '9c36a04e3ec05a9f799b623623385e537e6ae7c02e768a100576c5a1678c9645'
WORKLOAD_BYTES = 16_590_926
WORKLOADS = {f'{job}-{lane}': pin for lane in (0, 1) for job, pin in (
    ('anchor-a', '3ede84422e416f0633635c4a678e4d61695bc307e8d635ed2b7bb491d91313ec'),
    ('anchor-b', 'a73c8a60316230618fb6fd95171f90ddff23705c3606c2a102d1d884b92cd46d'))}


def table(*, generate=False):
    import credit_live_registration as previous
    import fresh_registration
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E991')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1010 registrations')
    return raw
