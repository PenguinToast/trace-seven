"""E1201. Four independent chance streams on fresh rounds after E1186."""
from hashlib import sha256


START, ROUNDS, MID = 2872, 240, 120
SEEDS = {'grow-a': (1753, 1759), 'grow-b': (1777, 1783)}
TABLE = 'a01e8e4675ad8fa86d3f27e3877e9b93b0e1e4fdea1704ad0fccdcf1955b6435'
REGISTRATIONS = 'aff3830166a65b1e6f99a320f9a72d25125c2f9cb3ef35d17e5196c8e98e386c'
WORKLOAD_BYTES = 99_432_948
WORKLOADS = {
    'grow-a-0': '62cede84c9c9419272889787fd1435da07d6d5ac811491ddc851641e8117cc86',
    'grow-a-1': 'b81486795df9f8696ae69294f607d4a56bb6a783e154083ebc5227716e2d0d20',
    'grow-b-0': '70fcf1eae5d440e956d9eb1bc2adcbf5424bcca2ca68492a6e3f315ee12bcd51',
    'grow-b-1': 'f4f20eede18067b9c74d1c85ae6e82f4f82e200b9af4edd68e2bcfcb032c1313',
}


def table(*, generate=False):
    # Operator only. Reserve the response rotations regardless of when
    # those experiments run.
    import fresh_registration
    import response_plan
    if START != response_plan.START + response_plan.ROUNDS:
        raise ValueError('Unexpected end of E1186')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1201 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)
