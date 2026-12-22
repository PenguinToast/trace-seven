"""E1442. Reserve four fresh ordinary streams beyond Traverse and Outlook."""
from hashlib import sha256


START, ROUNDS, MID = 4272, 240, 120
SEEDS = {'advance-a': (2069, 2081), 'advance-b': (2083, 2087)}
TABLE = 'c16396dce4c04e399e1d96a2dfbc5d18c405f7e8be97043c6c90f92cd7a7ac28'
REGISTRATIONS = '325e9537bbc2bcc7a0980b28c01eadc7f20e25e9dc3ddece95f5a77e9b71daf4'
WORKLOAD_BYTES = 99_470_384
WORKLOADS = {
    'advance-a-0': 'afc55f39a234a50480b9e917f4bf4565f6cf7e47fb19a45ada83892c8d194ed2',
    'advance-a-1': '3db801a075f0a085c79861c8c477ad3de6479d85a3f43841a8614811241e7373',
    'advance-b-0': 'ad59ec58a807072e76c4516d904489eaef5ecac60d9282fd33bfb91ae19416b4',
    'advance-b-1': 'b8ea961e6fb9bd9ff954bdbb3e3e6e232bb1841d71905c10a334491d90d4e14f',
}


def table(*, generate=False):
    # The planning waves reused Traverse. Outlook reserved its own 40 rounds.
    import fresh_registration
    import outlook_registration as outlook
    import traverse_registration as traverse
    if outlook.START != traverse.START + traverse.ROUNDS or START != outlook.START + outlook.ROUNDS:
        raise ValueError('Unexpected Traverse or Outlook boundary')
    seeds = {seed for pair in SEEDS.values() for seed in pair}
    if len(seeds) != 4 or any(seeds.intersection(pair) for course in (traverse, outlook)
                             for pair in course.SEEDS.values()):
        raise ValueError('Repeated Advance seed')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1442 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
