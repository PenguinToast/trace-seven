"""E1343. Reserve four fresh streams after both Summit and Cadence."""
from hashlib import sha256


START, ROUNDS, MID = 3992, 240, 120
SEEDS = {'traverse-a': (2003, 2011), 'traverse-b': (2017, 2039)}
TABLE = 'e8970e62c0cdf5f83ee8813555d83ae96bfd062400bab0069b1e166da2dbab91'
REGISTRATIONS = '5a65d2ef43f3a32d899a933429ba33eb1644ac272041ae177f9aa55e8b9540f9'
WORKLOAD_BYTES = 99_566_646
WORKLOADS = {
    'traverse-a-0': '4824d4b57cc46f966954ede7f838efeab97e1623fb3d4a66262458ebb17e25cf',
    'traverse-a-1': '31634d0005d9a3dc397d6452f905c80b7a4890343c1ddc89f20d1c97b07cc50d',
    'traverse-b-0': '7cd6131886202bfd4b5fc4c7e1f5e943ff29acb44216a0911d29c20ab04be010',
    'traverse-b-1': 'b25d0c9d35bf4536638825e6eb460595977b2eaaa4c652191ca0b6c34ad7ff31',
}


def table(*, generate=False):
    # Cadence ran before Summit but used the following 40 rounds.
    import cadence_registration as cadence
    import fresh_registration
    import summit_registration as summit
    if cadence.START != summit.START + summit.ROUNDS or START != cadence.START + cadence.ROUNDS:
        raise ValueError('Unexpected Summit or Cadence boundary')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1343 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
