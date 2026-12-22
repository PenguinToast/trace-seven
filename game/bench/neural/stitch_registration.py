"""E1259. Forty new paired rounds after Reach for the Runner gradient trial.

Each pair uses one set of shuffles. The second device reverses arm order.
"""
from hashlib import sha256


START, ROUNDS, MID = 3352, 40, 16
SEEDS = {'stitch-a': (1823, 1823), 'stitch-b': (1831, 1831)}
TREATMENT = {'stitch-a': 1, 'stitch-b': 0}
TABLE = '44b37bb0116eafffdb5bfb26cd083d4f6d5f7b38cfe877a0e9b89035d8c4b93a'
REGISTRATIONS = '8dd28298db2b68da9a32af88aae49aa97e8830e09c3e625c394f5c94167ee569'
WORKLOAD_BYTES = 16_610_595
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('stitch-a', 'b552c9b265a9ad4a7ddd82bfd5a68b70e7a7f90795f1bf8367e3608bcaf86313'),
    ('stitch-b', '3d39ea41b257f66c742b2527f296b2ead6e42fccaddaa0a1f2470b4a3e5b9563'))}
SMOKE = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('stitch-a', 'ee354173823c2f5117a5940758aaa880b15f91131277536ed071dee997584b88'),
    ('stitch-b', '9e989b1e3ee97056ef99b6b9cdf9b29ae47a260234cfa1963157461f465c65fb'))}


def table(*, generate=False):
    import fresh_registration
    import reach_registration as previous
    if START != previous.START + previous.ROUNDS:
        raise ValueError('Unexpected end of E1239')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1259 registrations')
    return raw
