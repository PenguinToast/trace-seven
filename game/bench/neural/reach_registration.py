"""E1239. Four independent chance streams on fresh rounds after E1201."""
from hashlib import sha256


START, ROUNDS, MID = 3112, 240, 120
SEEDS = {'reach-a': (1787, 1789), 'reach-b': (1801, 1811)}
TABLE = '7971252fd87149b82014ef8f3f904cfaee2fbb42c6e2e796902d960ba2cfa6d0'
REGISTRATIONS = '5400715edbdd529795f6e61cee9d57686b0e9e2ddda44a29b246489c7bc993e2'
WORKLOAD_BYTES = 99_590_837
WORKLOADS = {
    'reach-a-0': '01643ee3af6e8791bd3273238c46ecf22388a97159caf10950f9ebb032e3b97f',
    'reach-a-1': '64fa77b7de3093bfa1a482c189f86a3e0934ae12d141e04b546f00e6c554cbfd',
    'reach-b-0': '805f244290480f28a0ab3c06914e571e0ec7fad2aa6a74a6772faf6a085ea308',
    'reach-b-1': 'c3accb508a90f9c8db8ae6f9018435acab52becf3362f10d3aa44436570696ab',
}


def table(*, generate=False):
    # Mixed reuses its paired response registrations. Continue immediately after Grow.
    import fresh_registration
    import grow_registration
    if START != grow_registration.START + grow_registration.ROUNDS:
        raise ValueError('Unexpected end of E1201')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1239 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
