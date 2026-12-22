"""E1268. Unchanged scaling schedule with four fresh streams following Stitch."""
from hashlib import sha256


START, ROUNDS, MID = 3392, 240, 120
SEEDS = {'ascent-a': (1847, 1861), 'ascent-b': (1867, 1871)}
TABLE = '4580c15858c1179a7b8d85461a4e17158826302bd0f81bd6121fdada234d32ac'
REGISTRATIONS = '0ce972543aa96a75fb74bc05eba1a49a371fc5d21be614a46d803bc7962b57a4'
WORKLOAD_BYTES = 99_525_153
WORKLOADS = {
    'ascent-a-0': '57b3d0114aae7b3c823ea4967845b15adc9e34fc92f4e92a2847bb5d4207dd8c',
    'ascent-a-1': '4b7c67282b8ecad6ee31d16d390723a7159657e2d10ab26d201c97fd27cb8724',
    'ascent-b-0': '96a75e91a3b00fc9880541d114ce9e2177c9b47b26862bbce511e9d2977ff261',
    'ascent-b-1': 'b6e7040598c0464c21f77031596db1e793b6b3526f7deebadcea57877fef8cb2',
}


def table(*, generate=False):
    # The adjacent training slice belongs to Stitch, regardless of which
    # optimizer states continue. Do not reuse any of its registrations.
    import fresh_registration
    import stitch_registration
    if START != stitch_registration.START + stitch_registration.ROUNDS:
        raise ValueError('Unexpected end of E1259')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1268 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
